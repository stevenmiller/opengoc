// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed commands. A command names people, plans and choices by id; it never carries a balance, price or
//! resulting state. Every machine checks it against its own committed state and applies it the same way.
//!
//! The organiser kinds follow the original's organiser record list (docs/systems/multiplayer.md "Inside 15 and
//! 16"); the street kinds follow its live records ("Inside 13 and 14"). These are OpenGOC wire formats, not the
//! original's.
use crate::session::Session;
use canonical::Encode;
use serde::{Deserialize, Serialize};
use sim::plans::world::{Given, OrderCard};
use sim::world::{Class, ObjData, ObjId, World};
use sim::{actions, order_issue as oi, resources};

thread_local! {
    /// The commands one organiser or street input produced on the local view ([`capture`]).
    static OUT: std::cell::RefCell<Option<Vec<Live>>> = const { std::cell::RefCell::new(None) };
}

/// Records an organiser command when a multiplayer view is capturing input. Single player never captures: a no-op.
pub(crate) fn emit(cmd: Org) {
    emit_live(Live::Org(cmd));
}

/// Records a street or clock command when a multiplayer view is capturing input (organiser changes come as
/// [`Live::Org`]).
pub(crate) fn emit_live(cmd: Live) {
    OUT.with(|o| {
        if let Some(v) = o.borrow_mut().as_mut() {
            v.push(cmd);
        }
    });
}

/// [`crate::street_orders::give`] on a capturing view: the order becomes a [`Live::Street`] command.
pub(crate) fn street_hook(
    mode: crate::street_orders::Mode,
    sel: &[ObjId],
    target: Option<ObjId>,
    place: Option<&formats::save::objects::Pos>,
) -> bool {
    if !capturing() {
        return false;
    }
    emit_live(Live::Street {
        mode: mode as u8,
        sel: sel.iter().map(|id| id.0).collect(),
        target: target.filter(|_| mode.wants_person()).map(|t| t.0),
        place: place.filter(|_| !mode.wants_person()).map(|p| ([p.x, p.y], [p.f_4, p.f_5])),
    });
    true
}

/// Runs `f` with capture off: a command applied to the committed session is never captured again.
pub(crate) fn uncaptured<R>(f: impl FnOnce() -> R) -> R {
    let outer = OUT.with(|o| o.borrow_mut().take());
    let r = f();
    OUT.with(|o| *o.borrow_mut() = outer);
    r
}

/// Starts capturing a frame's input on a multiplayer view (any earlier capture is dropped).
pub(crate) fn start() {
    OUT.with(|o| *o.borrow_mut() = Some(Vec::new()));
}

/// Ends the capture and returns what it recorded.
pub(crate) fn stop() -> Vec<Live> {
    OUT.with(|o| o.borrow_mut().take()).unwrap_or_default()
}

/// Whether input is being captured (the caller is a multiplayer view).
pub(crate) fn capturing() -> bool {
    OUT.with(|o| o.borrow().is_some())
}

/// Runs one input on a multiplayer view and returns the commands it produced.
#[cfg(test)]
pub(crate) fn capture<R>(f: impl FnOnce() -> R) -> (R, Vec<Live>) {
    let outer = OUT.with(|o| o.borrow_mut().replace(Vec::new()));
    let r = f();
    let got = OUT.with(|o| std::mem::replace(&mut *o.borrow_mut(), outer)).unwrap_or_default();
    (r, got)
}

#[derive(Clone, Copy, Debug, Encode, PartialEq, Eq, Serialize, Deserialize)]
pub enum HireTo {
    Pool,
    Team(u32),
    Lieutenant,
}

#[derive(Clone, Copy, Debug, Encode, PartialEq, Eq, Serialize, Deserialize)]
pub enum Res {
    Give,
    Take,
    Buy,
    Sell,
}

#[derive(Clone, Copy, Debug, Encode, PartialEq, Eq, Serialize, Deserialize)]
pub enum Captive {
    Release,
    Assault,
    Kill,
}

/// An order card on the wire. Areas are sent as their bit bytes.
#[derive(Clone, Debug, Encode, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub kind: u8,
    pub pos: [i16; 2],
    pub sub: [u8; 2],
    pub target: Option<u32>,
    pub money: i32,
    pub area: Option<(u32, u32, Vec<u8>)>,
    pub men: u8,
    pub flags: u16,
    pub person: Option<u32>,
    pub f_24: u8,
    pub f_48: u8,
    pub f_49: u8,
    pub pos_4a: [i16; 2],
    pub sub_4a: [u8; 2],
    pub serials: Option<[i16; 2]>,
}

fn pos(p: &sim::behaviour::Pos) -> ([i16; 2], [u8; 2]) {
    ([p.x, p.y], [p.sx as u8, p.sy as u8])
}
fn unpos(xy: [i16; 2], sub: [u8; 2]) -> sim::behaviour::Pos {
    sim::behaviour::Pos { x: xy[0], y: xy[1], sx: sub[0] as i8, sy: sub[1] as i8 }
}
fn unpos_place(xy: [i16; 2], sub: [u8; 2]) -> formats::save::objects::Pos {
    formats::save::objects::Pos { x: xy[0], y: xy[1], f_4: sub[0], f_5: sub[1] }
}

impl Card {
    pub fn of(c: &OrderCard) -> Card {
        let (p, s) = pos(&c.pos);
        let (p4, s4) = pos(&c.pos_4a);
        Card {
            kind: c.kind,
            pos: p,
            sub: s,
            target: c.target.map(|t| t.0),
            money: c.money,
            area: c.area.as_ref().map(|a| (a.w, a.h, a.data.to_vec())),
            men: c.men,
            flags: c.flags,
            person: c.person.map(|t| t.0),
            f_24: c.f_24,
            f_48: c.f_48,
            f_49: c.f_49,
            pos_4a: p4,
            sub_4a: s4,
            serials: c.serials,
        }
    }
    fn card(&self) -> Result<OrderCard, &'static str> {
        if let Some((w, h, d)) = &self.area {
            // Block grid 40 x 32 or tile grid up to a large Fan city; never trust the stated size alone.
            if *w == 0 || *h == 0 || *w > 1024 || *h > 1024 || d.len() != (*w as usize * *h as usize).div_ceil(8) {
                return Err("Invalid order area");
            }
        }
        Ok(OrderCard {
            kind: self.kind,
            pos: unpos(self.pos, self.sub),
            target: self.target.map(ObjId),
            money: self.money,
            area: self.area.as_ref().map(|(w, h, d)| formats::save::objects::BitGrid { w: *w, h: *h, data: d.clone().into() }),
            men: self.men,
            flags: self.flags,
            person: self.person.map(ObjId),
            f_24: self.f_24,
            f_48: self.f_48,
            f_49: self.f_49,
            pos_4a: unpos(self.pos_4a, self.sub_4a),
            serials: self.serials,
        })
    }
}

/// One organiser change. Field names are ids (object indices), rows, models and flags.
#[derive(Clone, Debug, Encode, PartialEq, Eq, Serialize, Deserialize)]
pub enum Org {
    /// 0B / 0C / 23 / 2A / 2B: pay of a lieutenant, hood, accountant or lawyer.
    Wage { who: u32, wage: u16 },
    /// 01 / 02 / 0D / 11 / 13.
    Sack { who: u32 },
    /// 03 / 04 / 0E / 12 / 14.
    Kill { who: u32 },
    /// 05.
    Demote { lt: u32 },
    /// 06 / 09.
    Promote { who: u32 },
    /// 07.
    ToPool { who: u32 },
    /// 08 / 0A.
    Assign { who: u32, lt: u32 },
    /// 0F / 10 / 1A.
    Hire { who: u32, to: HireTo },
    /// 2F: every candidate joins the pool.
    HireAll,
    /// 2C.
    EvadeTax { acc: u32, on: bool },
    /// 2D. Our offer towards `target`.
    Offer { target: u8, stance: u8 },
    /// 1B..1E: weapon row of a holder.
    Weapon { holder: u32, row: u8, op: Res },
    /// 1F..22: vehicle model of a holder.
    Vehicle { holder: u32, model: u8, op: Res },
    /// 2E: take an official off the lawyer's payroll.
    CancelBribe { lawyer: u32, person: u32 },
    /// 17 / 18 / 19 by place in the gang's captive list.
    Captive { index: u16, op: Captive },
    /// 15: the job card's order (`give_order_with`), `bomb` as the card decided.
    Give { lt: u32, card: Card, bomb: Option<bool> },
    /// 15: the orders panel's order (`issue`; a repeat is confirmed at once, as the single-player panel does).
    Issue { lt: u32, card: Card },
    /// 15: a queued repeat confirmed.
    Again { lt: u32, plan: i32, bomb: Option<bool> },
    /// 15: Retry Order of last week's report entry `entry` for a lieutenant (a repeat is confirmed at once).
    Retry { lt: u32, entry: u16, bomb: Option<bool> },
    /// 16.
    Cancel { lt: u32, plan: i32, bomb: Option<bool> },
    /// 15: the accountant's audit card.
    Audit { acc: u32, target: u32, flags: u16 },
    /// The accountant's queued orders cleared.
    ClearAudits { acc: u32 },
    /// 15: the lawyer's card (head, give and the player's check; a failed check takes it back).
    Lawyer { law: u32, class: u8, price: i32, tiles: Option<(u32, u32, Vec<u8>)>, flags: u16, target: Option<u32> },
    /// The City Plan's Lieutenant's Area painted over blocks `x0, y0, x1, y1` (inclusive).
    Area { lt: u32, blocks: [i32; 4] },
    /// The lawyer's shown job `job` removed for Edit Order, then the lawyer's check again.
    LawyerEdit { law: u32, job: u16 },
    /// Buy information from informer `index` (of the city's available list) about the ticked gang slots.
    Informer { index: u8, ticks: [bool; sim::informer::SLOTS] },
    /// A lieutenant's team name (the edit box's commit).
    TeamName { lt: u32, name: Vec<u8> },
    /// 15: the lawyer's card when an equal job is queued already: the head and the give only (the job is added all
    /// the same); the repeat box's Yes ([`Org::StaffYes`]) runs the lawyer's check.
    LawyerAdd { law: u32, class: u8, price: i32, tiles: Option<(u32, u32, Vec<u8>)>, flags: u16, target: Option<u32> },
    /// 15: Retry Order of last week's report entry `entry` for the accountant (`law` false: an Audit) or the lawyer
    /// (retry.rs). An equal order queued already stops after the give: the repeat box asks ([`Org::StaffYes`]).
    RetryStaff { entry: u16, law: bool },
    /// The repeat box's Yes for the accountant or lawyer `staff`: the lawyer's check (a failure removes job
    /// `handle`), then the Retry Order's report entry `entry` done.
    StaffYes { staff: u32, law: bool, handle: u32, entry: Option<u16> },
}

/// The street and in-week commands, applied at the start of a tick window.
#[derive(Clone, Debug, Encode, PartialEq, Eq, Serialize, Deserialize)]
pub enum Live {
    /// 0A..0D / 12: Kill 0, Assault 1, Tail 2, Go to 3, Flee 4 by the selected people.
    Street { mode: u8, sel: Vec<u32>, target: Option<u32>, place: Option<([i16; 2], [u8; 2])> },
    /// 11: the shared speed (1, 2, 4, 8 or 10).
    Speed(u8),
    /// 0D..10: this seat's pause vote.
    Pause(bool),
    /// An organiser-style change in the week (pay from a building window and the like).
    Org(Org),
}

pub const MAX_SEL: usize = 64;
/// What a multiplayer view says about an action that is not offered there.
pub const NOT_IN_MP: &str = "Not available in a multiplayer game.";
pub const MAX_NAME: usize = 19;

fn id(w: &World, raw: u32) -> Result<ObjId, &'static str> {
    if (raw as usize) < w.objects.len() && !w.is_removed(ObjId(raw)) {
        Ok(ObjId(raw))
    } else {
        Err("No such person")
    }
}

/// `id` belongs to gang `g` (its boss object): a lieutenant, squad or pool hood, accountant or lawyer.
pub(crate) fn member(w: &World, gang: ObjId, raw: u32) -> Result<ObjId, &'static str> {
    let who = id(w, raw)?;
    if actions::gang_of(w, who) == Some(gang) || actions::squad_of(w, gang, who).is_some() {
        Ok(who)
    } else {
        Err("Not in your gang")
    }
}

fn lieutenant(w: &World, gang: ObjId, raw: u32) -> Result<ObjId, &'static str> {
    let lt = member(w, gang, raw)?;
    if w.obj(lt).class == Class::T1F && crate::overlays::lieutenants(w, actions::gang_index(w, gang) as usize).contains(&lt) {
        Ok(lt)
    } else {
        Err("Not your lieutenant")
    }
}

fn staff(w: &World, gang: ObjId, raw: u32, list: &str) -> Result<ObjId, &'static str> {
    let who = id(w, raw)?;
    if w.obj(gang).child_list(list).contains(&who) {
        Ok(who)
    } else {
        Err("Not your staff")
    }
}

fn given(g: Given) -> Result<(), &'static str> {
    match g {
        Given::Added { .. } => Ok(()),
        Given::Duplicate { .. } => Ok(()),
        Given::Refused(_) => Err("The lieutenant cannot do that"),
        Given::Smaller { .. } => Err("A smaller area would fit"),
    }
}

/// `Org_recheck_plans` after a squad change (organiser.rs `recheck`): the world part only.
fn recheck(s: &mut Session, gang: ObjId, lt: Option<ObjId>) {
    if let Some(lt) = lt.filter(|&l| !s.world.is_removed(l) && matches!(s.world.obj(l).data, ObjData::T1F(_))) {
        s.with_serial(|w, n| sim::plans::world::recheck_plans_first(w, gang, lt, n));
    }
}

/// What an applied command did beyond the world change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Done {
    /// The gang's lawyer took a Go straight job (its check passed): that player's game ends (docs/systems/multiplayer.md).
    pub straight: bool,
}

/// Checks and applies one organiser change for gang `g`, and says what it did beyond the world change. A refusal
/// leaves the world as it was.
pub(crate) fn apply_org_out(s: &mut Session, g: usize, cmd: &Org) -> Result<Done, &'static str> {
    uncaptured(|| apply_org_now(s, g, cmd))
}

fn apply_org_now(s: &mut Session, g: usize, cmd: &Org) -> Result<Done, &'static str> {
    if g >= s.world.gangs.len() {
        return Err("No such gang");
    }
    let gang = s.world.gangs[g].boss;
    let was = s.world.values.g_505;
    s.world.values.g_505 = g as u8;
    let r = apply_inner(s, g, gang, cmd);
    s.world.values.g_505 = was;
    r
}

/// The lawyer's last job is Go straight (0x27).
fn last_is_straight(w: &World, law: ObjId) -> bool {
    matches!(&w.obj(law).data, ObjData::T1B(p) if p.items.last().is_some_and(|it| it.head.f_10 == 0x27))
}

/// The lawyer card's head and give (0x5B8DC0, `Lawyer_job_add` 0x760A70): the new job's handle and whether an
/// equal job was queued already.
fn lawyer_add(
    s: &mut Session,
    law: ObjId,
    class: u8,
    price: i32,
    tiles: &Option<(u32, u32, Vec<u8>)>,
    flags: u16,
    target: Option<ObjId>,
) -> Result<oi::LawyerGiven, &'static str> {
    let grid = tiles.as_ref().map(|(tw, th, d)| formats::save::objects::BitGrid { w: *tw, h: *th, data: d.clone().into() });
    if let Some(gr) = &grid {
        if gr.w > 1024 || gr.h > 1024 || gr.data.len() != (gr.w as usize * gr.h as usize).div_ceil(8) {
            return Err("Invalid lawyer area");
        }
    }
    if oi::lawyer_type(class) == 0 {
        return Err("Invalid lawyer order");
    }
    let mut head = s.with_serial(|w, n| oi::lawyer_head(w, class, price, grid.as_ref(), flags, n));
    Ok(s.with_serial(|w, n| oi::lawyer_give(w, law, &mut head, target.filter(|_| class == 0x19), n)))
}

/// `Lawyer_jobs_check` 0x760880 after a give (law_card.rs / retry.rs): a negative result removes job `handle`; else a
/// Retry Order's entry `entry` is done, unless the job was Go straight (which ends that player's game instead).
fn lawyer_yes(s: &mut Session, g: usize, law: ObjId, handle: u32, entry: Option<usize>, done: &mut Done) -> Result<(), &'static str> {
    if oi::lawyer_check_player(&mut s.world, g, law) < 0 {
        oi::lawyer_job_remove(&mut s.world, law, handle);
        return Err("The lawyer cannot do that");
    }
    if last_is_straight(&s.world, law) {
        done.straight = true;
    } else if let Some(k) = entry {
        crate::organiser::reports::retry_done(&mut s.world, k);
    }
    Ok(())
}

fn apply_inner(s: &mut Session, g: usize, gang: ObjId, cmd: &Org) -> Result<Done, &'static str> {
    use Org::*;
    let mut done = Done::default();
    let w = &mut s.world;
    match *cmd {
        Wage { who, wage } => {
            let who = member(w, gang, who)?;
            if wage > 999 || !actions::set_wage(w, who, wage as i16) {
                return Err("Cannot set pay");
            }
        }
        Sack { who } | Kill { who } => {
            let who = member(w, gang, who)?;
            let from = actions::squad_of(w, gang, who).flatten();
            let ok = if matches!(cmd, Sack { .. }) { actions::sack(w, gang, who) } else { actions::kill(w, gang, who) };
            if !ok {
                return Err("Cannot remove");
            }
            recheck(s, gang, from);
        }
        Demote { lt } => {
            let lt = lieutenant(w, gang, lt)?;
            let new = actions::demote(w, gang, lt).map_err(|_| "Cannot demote")?;
            actions::note_demoted(w, gang, new);
        }
        Promote { who } => {
            let who = member(w, gang, who)?;
            let from = actions::squad_of(w, gang, who).flatten();
            let new = actions::promote(w, gang, who).map_err(|_| "Cannot promote")?;
            actions::forget_demoted(w, gang, new);
            recheck(s, gang, from);
        }
        ToPool { who } => {
            let who = member(w, gang, who)?;
            let from = actions::squad_of(w, gang, who).flatten();
            actions::send_to_pool(w, gang, who).map_err(|_| "Cannot send to the pool")?;
            recheck(s, gang, from);
        }
        Assign { who, lt } => {
            let who = member(w, gang, who)?;
            let lt = lieutenant(w, gang, lt)?;
            let from = actions::squad_of(w, gang, who).flatten();
            actions::assign(w, gang, who, lt).map_err(|_| "Cannot join that team")?;
            recheck(s, gang, Some(from.unwrap_or(lt)));
        }
        Hire { who, to } => {
            let who = staff(w, gang, who, "any")?;
            if matches!(w.obj(who).class, Class::T1C | Class::T1F) {
                return Err("Not a recruit");
            }
            let to = match to {
                HireTo::Pool => actions::Hire::Pool,
                HireTo::Lieutenant => actions::Hire::Lieutenant,
                HireTo::Team(lt) => actions::Hire::Team(lieutenant(w, gang, lt)?),
            };
            let hood = w.obj(who).class == Class::Hood;
            actions::hire(w, gang, who, to).map_err(|_| "Cannot hire")?;
            if let (actions::Hire::Team(lt), true) = (to, hood) {
                recheck(s, gang, Some(lt));
            }
        }
        HireAll => {
            actions::hire_all(w, gang);
        }
        EvadeTax { acc, on } => {
            let acc = staff(w, gang, acc, "t1a")?;
            if !actions::set_evade_tax(w, acc, on) {
                return Err("Cannot change tax");
            }
        }
        Offer { target, stance } => {
            if usize::from(target) >= w.gangs.len() || stance > 4 {
                return Err("Invalid offer");
            }
            actions::set_offer(w, gang, target, stance);
        }
        Weapon { holder, row, op } | Vehicle { holder, model: row, op } => {
            let holder = member(w, gang, holder)?;
            let k = usize::from(row);
            let weapon = matches!(cmd, Weapon { .. });
            if (weapon && k >= resources::WEAPON_PRICES.len()) || (!weapon && k >= resources::VEHICLE_PRICES.len()) {
                return Err("Invalid item");
            }
            let r = match (weapon, op) {
                (true, Res::Give) => resources::give_weapon(w, gang, holder, k),
                (true, Res::Take) => resources::take_weapon(w, gang, holder, k),
                (true, Res::Buy) => resources::buy_weapon(w, gang, holder, k),
                (true, Res::Sell) => resources::sell_weapon(w, gang, holder, k),
                (false, Res::Give) => resources::give_vehicle(w, gang, holder, k),
                (false, Res::Take) => resources::take_vehicle(w, gang, holder, k),
                (false, Res::Buy) => resources::buy_vehicle(w, gang, holder, k),
                (false, Res::Sell) => resources::sell_vehicle(w, gang, holder, k),
            };
            r.map_err(|_| "No stock, money or room")?;
            // as the organiser's weapon and vehicle changes: the holder's plans checked again (0x5BBB30)
            if matches!(s.world.obj(holder).data, ObjData::T1F(_)) {
                recheck(s, gang, Some(holder));
            }
        }
        CancelBribe { lawyer, person } => {
            let law = staff(w, gang, lawyer, "t1b")?;
            let person = id(w, person)?;
            if !resources::cancel_bribe_of(w, law, person) {
                return Err("Not on the payroll");
            }
        }
        Captive { index, op } => {
            let k = usize::from(index);
            let ok = match op {
                self::Captive::Release => sim::captive_week::release(w, gang, k),
                self::Captive::Kill => sim::captive_week::kill(w, gang, k).is_some(),
                self::Captive::Assault => {
                    let lts = crate::organiser::reports::lt_slots(w, gang);
                    let (fists, intel) = sim::captive_week::assault_values(w, &lts);
                    sim::captive_week::assault(w, gang, k, fists, intel).is_some()
                }
            };
            if !ok {
                return Err("No such captive");
            }
        }
        Give { lt, ref card, bomb } => {
            let lt = lieutenant(w, gang, lt)?;
            let card = card.card()?;
            given(s.with_serial(|w, n| sim::plans::world::give_order_with(w, gang, lt, &card, n, bomb)))?;
        }
        Issue { lt, ref card } => {
            let lt = lieutenant(w, gang, lt)?;
            let card = card.card()?;
            match s.with_serial(|w, n| oi::issue(w, gang, lt, &card, n)) {
                Given::Duplicate { id } => given(s.with_serial(|w, n| sim::plans::world::confirm_plan(w, gang, lt, id, n)))?,
                other => given(other)?,
            }
        }
        Retry { lt, entry, bomb } => {
            let lt = lieutenant(w, gang, lt)?;
            let k = usize::from(entry);
            if k >= w.game.report.entries.len() || !crate::organiser::reports::retry_ok(w, k, Some(lt)) {
                return Err("Nothing to retry");
            }
            let card = crate::organiser::reports::retry_card(w, k).ok_or("Nothing to retry")?;
            let r = match s.with_serial(|w, n| sim::plans::world::give_order_with(w, gang, lt, &card, n, bomb)) {
                Given::Duplicate { id } => s.with_serial(|w, n| sim::plans::world::confirm_plan_with(w, gang, lt, id, n, bomb)),
                other => other,
            };
            given(r)?;
            crate::organiser::reports::retry_done(&mut s.world, k);
        }
        Again { lt, plan, bomb } => {
            let lt = lieutenant(w, gang, lt)?;
            if sim::plans::world::find_plan(w, lt, plan).is_none() {
                return Err("No such plan");
            }
            given(s.with_serial(|w, n| sim::plans::world::confirm_plan_with(w, gang, lt, plan, n, bomb)))?;
        }
        Cancel { lt, plan, bomb } => {
            let lt = lieutenant(w, gang, lt)?;
            if !oi::plan_lines(w, lt).iter().any(|p| p.id == plan) {
                return Err("No such plan");
            }
            match bomb {
                None => s.with_serial(|w, n| oi::cancel(w, gang, lt, plan, n)),
                Some(b) => {
                    let _ = s.with_serial(|w, n| sim::plans::world::cancel_plan_with(w, gang, lt, plan, n, Some(b)));
                }
            }
        }
        Audit { acc, target, flags } => {
            let acc = staff(w, gang, acc, "t1a")?;
            let target = id(w, target)?;
            let r = s.with_serial(|w, n| oi::issue_audit(w, acc, target, flags, n));
            if !r.queued {
                return Err("The accountant cannot do that");
            }
        }
        ClearAudits { acc } => {
            let acc = staff(w, gang, acc, "t1a")?;
            sim::tick::accountant_orders::clear_orders(w, acc);
        }
        Lawyer { law, class, price, ref tiles, flags, target } => {
            let law = staff(w, gang, law, "t1b")?;
            let target = target.map(|t| id(w, t)).transpose()?;
            let r = lawyer_add(s, law, class, price, tiles, flags, target)?;
            lawyer_yes(s, g, law, r.handle, None, &mut done)?;
        }
        LawyerAdd { law, class, price, ref tiles, flags, target } => {
            let law = staff(w, gang, law, "t1b")?;
            let target = target.map(|t| id(w, t)).transpose()?;
            lawyer_add(s, law, class, price, tiles, flags, target)?;
        }
        RetryStaff { entry, law } => {
            let k = usize::from(entry);
            let kind = match w.game.report.entries.get(k).map(|e| &e.data) {
                Some(formats::save::report::EntryData::WithList { object, .. }) => object.b_c,
                _ => return Err("Nothing to retry"),
            };
            // the lieutenant only matters to 0x4AF490 as being shown: any id stands for it
            if law != (0x26..=0x29).contains(&kind) || (!law && kind != 0x24) || !crate::organiser::reports::retry_ok(w, k, Some(gang)) {
                return Err("Nothing to retry");
            }
            let st = w.obj(gang).child_list(if law { "t1b" } else { "t1a" }).first().copied().ok_or("No such staff")?;
            let (mut head, target) = s.with_serial(|w, n| crate::organiser::reports::retry_head(w, k, n)).ok_or("Nothing to retry")?;
            if !law {
                let r = s.with_serial(|w, n| sim::tick::accountant_orders::give_order(w, st, &mut head, target, n));
                if !r.queued {
                    return Err("The accountant cannot do that");
                }
                if !r.duplicate {
                    crate::organiser::reports::retry_done(&mut s.world, k);
                }
            } else {
                let r = s.with_serial(|w, n| oi::lawyer_give(w, st, &mut head, target, n));
                if !r.duplicate {
                    lawyer_yes(s, g, st, r.handle, Some(k), &mut done)?;
                }
            }
        }
        StaffYes { staff: who, law, handle, entry } => {
            let st = staff(w, gang, who, if law { "t1b" } else { "t1a" })?;
            let k = entry.map(usize::from);
            if k.is_some_and(|k| k >= w.game.report.entries.len()) {
                return Err("Nothing to retry");
            }
            if law {
                if !oi::lawyer_jobs(w, st).iter().any(|j| j.handle == handle) {
                    return Err("No such lawyer job");
                }
                lawyer_yes(s, g, st, handle, k, &mut done)?;
            } else {
                let k = k.ok_or("Nothing to retry")?;
                crate::organiser::reports::retry_done(&mut s.world, k);
            }
        }
        Area { lt, blocks } => {
            let lt = lieutenant(w, gang, lt)?;
            let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
            if blocks[0] > blocks[2] || blocks[1] > blocks[3] || blocks[2] < 0 || blocks[3] < 0 || blocks[0] >= bw || blocks[1] >= bh {
                return Err("That area is off the map");
            }
            crate::overlays::paint_area(w, lt, blocks[0], blocks[1], blocks[2], blocks[3]);
        }
        LawyerEdit { law, job } => {
            let law = staff(w, gang, law, "t1b")?;
            let jobs = oi::lawyer_jobs(w, law);
            let j = jobs.get(usize::from(job)).ok_or("No such lawyer job")?;
            oi::lawyer_job_remove(w, law, j.handle);
            let _ = oi::lawyer_check_player(&mut s.world, g, law);
        }
        Informer { index, ticks } => {
            let listed = sim::informer::available(w);
            let inf = *listed.get(usize::from(index)).ok_or("No such informer")?;
            if !ticks.contains(&true) {
                return Err("Nothing chosen");
            }
            let knows = sim::informer::knowledge(w, inf, g);
            let mut price = 0;
            for (k, &t) in ticks.iter().enumerate() {
                if t {
                    price += sim::informer::price(w, inf, sim::informer::slot_gang(k), g, knows[k]);
                }
            }
            // The organiser's Accept is disabled while the cash is short (informer.rs `buy`).
            if price > sim::week::gang_data(w, g).cash as i32 {
                return Err("Not enough cash");
            }
            sim::informer::buy(w, &listed, knows, ticks, g, price);
        }
        TeamName { lt, ref name } => {
            let lt = lieutenant(w, gang, lt)?;
            if name.len() > MAX_NAME || name.contains(&0) {
                return Err("Invalid team name");
            }
            if let ObjData::T1F(p) = &mut w.obj_mut(lt).data {
                let mut b = name.clone();
                b.push(0);
                p.blob.0 = b;
            }
        }
    }
    Ok(done)
}

/// Checks and applies a live command for gang `g` at the start of a tick window.
pub(crate) fn apply_live(s: &mut Session, g: usize, cmd: &Live) -> Result<Done, &'static str> {
    uncaptured(|| apply_live_now(s, g, cmd))
}

fn apply_live_now(s: &mut Session, g: usize, cmd: &Live) -> Result<Done, &'static str> {
    match cmd {
        Live::Speed(_) | Live::Pause(_) => Err("Shared clock commands are the driver's"),
        Live::Org(o) => apply_org_out(s, g, o),
        Live::Street { mode, sel, target, place } => {
            let mode = crate::street_orders::Mode::from_index(*mode).ok_or("Invalid order")?;
            if sel.is_empty() || sel.len() > MAX_SEL {
                return Err("Select up to 64 people");
            }
            let w = &s.world;
            let mut people = Vec::with_capacity(sel.len());
            for &raw in sel {
                let who = id(w, raw)?;
                if !crate::street_orders::is_own_hood(w, who, g as u8) || people.contains(&who) {
                    return Err("Not your hood");
                }
                people.push(who);
            }
            let target = target.map(|t| id(w, t)).transpose()?;
            if mode.wants_person() != target.is_some() {
                return Err("Order needs a target");
            }
            let place = match place {
                Some((xy, sub)) => {
                    let (mw, mh) = (w.game.city.blocks_w as i32 * 5, w.game.city.blocks_h as i32 * 5);
                    if !(0..mw).contains(&i32::from(xy[0])) || !(0..mh).contains(&i32::from(xy[1])) {
                        return Err("Outside city");
                    }
                    Some(unpos_place(*xy, *sub))
                }
                None if mode == crate::street_orders::Mode::GoTo => return Err("Go to needs a place"),
                None => None,
            };
            let was = s.world.values.g_505;
            s.world.values.g_505 = g as u8;
            // The selection marks as the street view's toggle sets them (0x70C0D0), then the maker.
            crate::street_orders::mark(&mut s.world, &people);
            let mut list = people;
            crate::street_orders::give(&mut s.world, &mut s.tick, &mut list, mode, target, place);
            s.world.values.g_505 = was;
            Ok(Done::default())
        }
    }
}
