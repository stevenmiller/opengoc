// SPDX-License-Identifier: GPL-3.0-or-later
//! The weekly part of the captives (gang list `+0x17C`, saved as the gang's `paths`; made by kidnap phase 6,
//! `tick::captive`): `Gang_week_update` 0x6CFB30 (gang in play) runs 0x4A79C0 and then 0x4A7A10 on each record of
//! the list, after the intel records 0x6DF4C0 and before the HQ check (decomp l. 505-530; the out-of-game branch
//! runs 0x4A79C0 alone). No RNG. Run 29, from the decompile and the disassembly of 0x4A79C0..0x4A7CB0.
//!
//! `Captive_week` 0x4A79C0 (record c, victim v = `+0x4`):
//! 1. `+0x4C` -= 1 while positive;
//! 2. `Hood_change_loyalty` 0x463400(+8) on the victim (`+0x9C`, clamped at 255);
//! 3. while `+0x50` < 4 and the victim has a gang (`+0x74`): `Person_set_attitude_hit` 0x6DF6E0 on that gang boss
//!    (captor gang byte `+0x54`, 0x10): its hostility to the captors + 0x10, at least 0x6A;
//! 4. `+0x58` = 0, `+0x50` += 1.
//!
//! `Captive_talk` 0x4A7A10 (c): with `+0x58` = 0 (always, after 0x4A79C0): `+0x58` = 1; best = the highest
//! intimidation (`+0xB2`, skill 6) of the captor gang's people (`Gang_list_people` 0x6D93B0 of
//! `Game_gang_by_index(+0x54)`) of class 0x1D / 0x1C / 0x1F; the victim talks when
//! `best + Actor_attitude(v, v+0x84 & 0x1F) > (v+0x9C >> 2) + Actor_attitude(v, +0x54)` (signed compare at 0x4A7B70):
//! `+0x08` = 1, every person of `+0xC` gets `HoodBase_mark_known` 0x4615A0(+0x54) (`+0x84 |= 0x100 << g`, g < 4),
//! and every position of `+0x2C` whose tile has kind 1..10 (vt `+0x20`) gets `Tile_set_gang_bit` 0x5256E0(+0x54)
//! (vt `+0x94`, the tile itself: `+0x28 |= (1 << g) & 0xF`).

use crate::world::{ObjData, ObjId, Ref, World};

/// What one week of the captive records of a gang did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CaptivesWeek {
    /// Records walked.
    pub records: u32,
    /// Attitude hits on the victims' gangs (`+0x50` < 4).
    pub attitude_hits: u32,
    /// Records whose victim talked (`+0x08` = 1).
    pub talked: u32,
    /// People marked known / tiles marked known by the talking victims.
    pub people_marked: u32,
    pub tiles_marked: u32,
    /// Records without a victim (the original reads through NULL; Week_fix_references removes them first).
    pub no_victim: u32,
}

/// The intimidation skill (`+0xB2`, skill 6) of a 0x1D / 0x1C / 0x1F person, `None` for the other classes.
fn intimidation(d: &ObjData) -> Option<u8> {
    match d {
        ObjData::T1C(t) => Some(t.base.skills[6]),
        ObjData::T1F(t) => Some(t.base.base.skills[6]),
        ObjData::Hood(h) => Some(h.skills[6]),
        _ => None,
    }
}

/// The loop of `Gang_week_update` 0x6CFB30 over gang slot `i`'s captive list `+0x17C`: 0x4A79C0 then 0x4A7A10
/// on each record (see the module doc).
pub fn captives_week(w: &mut World, i: usize) -> CaptivesWeek {
    captives_walk(w, i, true)
}

/// The out-of-game branch of 0x6CFB30 (gang `+0x4CD` set): 0x4A79C0 alone on each record (decomp l. 44-74).
pub fn captives_week_out_of_game(w: &mut World, i: usize) -> CaptivesWeek {
    captives_walk(w, i, false)
}

fn captives_walk(w: &mut World, i: usize, talk: bool) -> CaptivesWeek {
    let mut r = CaptivesWeek::default();
    let Some(boss) = w.gangs.get(i).map(|s| s.boss) else { return r };
    let n = match &w.obj(boss).data {
        ObjData::Gang(d) => d.paths.len(),
        _ => return r,
    };
    for k in 0..n {
        r.records += 1;
        let victim = w.obj(boss).links.iter().find(|l| l.field == "paths.+0x4" && l.at[0] == k as u32).and_then(|l| l.target.obj());
        // 0x4A79C0
        let (g, f50) = {
            let ObjData::Gang(d) = &mut w.obj_mut(boss).data else { unreachable!() };
            let c = &mut d.paths[k];
            if (c.f_4c as i32) > 0 {
                c.f_4c -= 1;
            }
            (c.f_54, c.f_50 as i32)
        };
        let Some(v) = victim else {
            r.no_victim += 1;
            if let ObjData::Gang(d) = &mut w.obj_mut(boss).data {
                d.paths[k].f_50 = d.paths[k].f_50.wrapping_add(1);
            }
            continue;
        };
        if let Some(h) = crate::actions::hb_mut(&mut w.obj_mut(v).data) {
            h.loyalty = (i32::from(h.loyalty) + 8).clamp(0, 255) as u8;
        }
        if f50 < 4 {
            if let Some(vg) = w.obj(v).link("+0x74").and_then(Ref::obj) {
                crate::tick::plan_finish::attitude_hit(w, vg, g, 0x10);
                r.attitude_hits += 1;
            }
        }
        if let ObjData::Gang(d) = &mut w.obj_mut(boss).data {
            d.paths[k].f_50 = d.paths[k].f_50.wrapping_add(1);
        }
        // 0x4A7A10 (0x4A79C0 cleared `+0x58`, so the test runs and sets it again); the out-of-game branch leaves
        // `+0x58` = 0
        if talk {
            w.captive_talked.entry(boss).or_default().insert(v);
            if talks(w, v, g) {
                r.talked += 1;
                talk_effects(w, boss, k, g, v, false, &mut r);
            }
        } else if let Some(s) = w.captive_talked.get_mut(&boss) {
            s.remove(&v);
        }
    }
    r
}

/// What a talking victim gives away (the end of 0x4A7A10): record `+0x08` = 1, every person of `+0xC` known to gang
/// `g` (`HoodBase_mark_known` 0x4615A0, g < 4), every tile of `+0x2C` of kind 1..10 marked for g (0x5256E0).
fn talk_effects(w: &mut World, boss: ObjId, k: usize, g: u8, victim: ObjId, assault: bool, r: &mut CaptivesWeek) {
    let people: Vec<ObjId> = w
        .obj(boss)
        .links
        .iter()
        .filter(|l| l.field == "paths.+0xC" && l.at[0] == k as u32)
        .filter_map(|l| l.target.obj())
        .collect();
    let points = {
        let ObjData::Gang(d) = &mut w.obj_mut(boss).data else { unreachable!() };
        d.paths[k].f_08 = 1;
        d.paths[k].points.clone()
    };
    for p in people {
        if g < 4 {
            if let Some(h) = crate::actions::hb_mut(&mut w.obj_mut(p).data) {
                h.flags |= 0x100 << g;
                r.people_marked += 1;
            }
        } else if crate::gang_bits::is_wide(w, g as usize) && crate::actions::hb_mut(&mut w.obj_mut(p).data).is_some() {
            crate::gang_bits::hood_mark(w, p, g as usize);
            r.people_marked += 1;
        }
    }
    for p in points {
        if let Some((bi, k)) = crate::building_window::tile_index(w, p.x, p.y) {
            crate::incidents::discover(w, bi, k, g, Some(victim), crate::incidents::DiscoveryMethod::Captive { assault });
        }
        if let Some(b) = crate::buildings::building_at_mut(w, p.x, p.y) {
            b.bits_28 |= ((1u32 << (g & 0x1F)) & 0xF) as u8;
            r.tiles_marked += 1;
            crate::gang_bits::mark_at(w, i32::from(p.x), i32::from(p.y), g as usize);
        }
    }
}

/// The test of 0x4A7A10: does victim `v` tell captor gang `g`?
fn talks(w: &World, v: ObjId, g: u8) -> bool {
    let Some(captor) = w.gangs.get(usize::from(g)).map(|s| s.boss) else { return false };
    let best = crate::tick::captive::gang_people(w, captor).into_iter().filter_map(|p| intimidation(&w.obj(p).data)).max().unwrap_or(0);
    let Some(h) = w.obj(v).data.hood_base() else { return false };
    let own = (h.flags & 0x1F) as usize;
    let loy4 = i32::from(h.loyalty >> 2);
    let a_own = i32::from(crate::gang_assets::attitude(w, v, own));
    let a_cap = i32::from(crate::gang_assets::attitude(w, v, usize::from(g)));
    i32::from(best) + a_own > loy4 + a_cap
}

/// GZ16: a squad hood can still carry both Kidnap bits (0x4E1790) in his gang's held list
/// after the escort has ended, with no prisoner record to release him. Only repair that list,
/// never a squad in transit. As for Release (0x4A7CD0), the normal weekly pass moves him back.
pub fn release_orphaned_hoods(w: &mut World) {
    let mut orphaned = Vec::new();
    for gang in &w.gangs {
        for &id in w.obj(gang.boss).child_list("hoods_b") {
            let o = w.obj(id);
            let ObjData::Hood(h) = &o.data else { continue };
            if h.base.flags & 0x8_0080 == 0x8_0080 && o.data.life_state() == Some(0)
                && o.owner == Some((gang.boss, "hoods_b")) && o.link("+0xA4").and_then(Ref::obj).is_none()
                && h.base.base.base.route.is_none()
            {
                orphaned.push(id);
            }
        }
    }
    if orphaned.is_empty() {
        return;
    }
    for gang in &w.gangs {
        for link in &w.obj(gang.boss).links {
            if link.field == "paths.+0x4" {
                orphaned.retain(|&id| Some(id) != link.target.obj());
            }
        }
    }
    for (agency, fbi) in [(w.lists.t21, false), (w.lists.t22, true)] {
        if let Some(agency) = agency {
            let held = crate::police_week::custody_list(w, agency, fbi);
            orphaned.retain(|id| !held.contains(id));
        }
    }
    for id in orphaned {
        if let ObjData::Hood(h) = &mut w.obj_mut(id).data {
            h.base.flags &= !0x8_0080;
        }
    }
}

/// `Captive_release` 0x4A7CD0, the Prisoners report's Release (0x682F60, single player) on record `k` of gang
/// object `gang`'s captive list `+0x17C`: the record's `+0x55` = 1 ("(Released)"; the human turn's step 2 drops it,
/// [`crate::human_turn::drop_released_captives`]) and the victim's `+0x84` bits 0x80 and 0x80000 cleared. False when
/// there is no such record or it is done already (the report's actions are disabled then, 0x4AE3A0). Run 35 J.
pub fn release(w: &mut World, gang: ObjId, k: usize) -> bool {
    let victim = w.obj(gang).links.iter().find(|l| l.field == "paths.+0x4" && l.at[0] == k as u32).and_then(|l| l.target.obj());
    let ObjData::Gang(d) = &mut w.obj_mut(gang).data else { return false };
    let Some(rec) = d.paths.get_mut(k).filter(|r| r.f_55 == 0) else { return false };
    rec.f_55 = 1;
    if let Some(h) = victim.and_then(|v| crate::tick::people::hood_base_mut(&mut w.obj_mut(v).data)) {
        h.flags &= !0x8_0080;
    }
    true
}

// ---------------------------------------------------------------------------------------------------------------
// The Prisoners report's Kill and Assault (run 35 N, from the disassembly; emulator golden `prisoner_golden.rs`)

/// The record `k` of gang object `gang`'s captive list `+0x17C`: (captor byte `+0x54`, `+0x55`, victim `+0x4`).
fn record(w: &World, gang: ObjId, k: usize) -> Option<(u8, u8, Option<ObjId>)> {
    let ObjData::Gang(d) = &w.obj(gang).data else { return None };
    let r = d.paths.get(k)?;
    let v = w.obj(gang).links.iter().find(|l| l.field == "paths.+0x4" && l.at[0] == k as u32).and_then(|l| l.target.obj());
    Some((r.f_54, r.f_55, v))
}

/// Takes the first `v` out of `owner`'s child list `field` (a plain `List_remove`); true if he was there.
fn take(w: &mut World, owner: ObjId, field: &'static str, v: ObjId) -> bool {
    let Some(c) = w.obj_mut(owner).children.iter_mut().find(|c| c.field == field) else { return false };
    let Some(i) = c.ids.iter().position(|&x| x == v) else { return false };
    c.ids.remove(i);
    true
}

/// `Lieutenant_drop_hood` 0x48DC70 (lieutenant vt `+0x15C`) as `Gang_unlink_member` calls it: `v` out of the
/// lieutenant's `+0x114` (`hoods`) or `+0x1A0` (`hoods_a`), each a "found". Then the original's slip: the `+0x1E0`
/// (`hoods_b`) removal's result is tested the wrong way round (0x48DCD3 `JNZ`): **not** found there answers
/// "found" without taking him out anywhere; found (and taken out) goes on with the gangsters `+0x1C0`: out of a
/// gangster's `+0x114` = found, the gangster himself = found (his `+0x114` hoods leave him: each one with a gang
/// (`+0x84 & 0x1F` != 0xF) joins the lieutenant's `+0x1A0` (`List_add_unique2` with `ECX` = `EBP` = lieutenant +
/// 0x1A0, 0x48DC9C / 0x48DE05), each one's `+0xBC` = 0; then his `+0x154` = 0 and he leaves `+0x1C0` (0x48DE5C..
/// 0x48DE75); run 49 d disassembly), else "not found". The lists he was taken out of are pushed to `out`.
fn drop_hood(w: &mut World, lt: ObjId, v: ObjId, out: &mut Vec<(ObjId, &'static str)>, fix: bool) -> bool {
    for f in ["hoods", "hoods_a"] {
        if take(w, lt, f, v) {
            out.push((lt, f));
            return true;
        }
    }
    let in_b = take(w, lt, "hoods_b", v);
    if in_b {
        out.push((lt, "hoods_b"));
    }
    if fix {
        // GZ1 fixed: found in `+0x1E0` = found; else his gangsters
        if in_b {
            return true;
        }
    } else if !in_b {
        return true;
    }
    for c in w.obj(lt).child_list("type1c").to_vec() {
        if take(w, c, "hoods", v) {
            out.push((c, "hoods"));
            return true;
        }
        if c == v {
            for h in w.obj(c).child_list("hoods").to_vec() {
                take(w, c, "hoods", h);
                let gang = w.obj(h).data.hood_base().map_or(0xF, |b| b.flags) & 0x1F != 0xF;
                if gang {
                    crate::actions::attach(w, h, lt, "hoods_a");
                } else {
                    w.obj_mut(h).owner = None;
                }
                w.obj_mut(h).links.retain(|l| l.field != "+0xBC");
            }
            w.obj_mut(c).links.retain(|l| l.field != "+0x154");
            take(w, lt, "type1c", v);
            out.push((lt, "type1c"));
            return true;
        }
    }
    false
}

/// `Gang_unlink_member` 0x6D80A0 (thiscall gang, person): the plain list removal the captive kill uses (not
/// `Gang_remove_member` 0x6D87A0: no loyalty, no release). In order: the accountant `+0x488` / lawyer `+0x48C`
/// slot cleared; the pool `+0x13C` (the first entry with that pointer; its cursor `+0x144` moved off the node, not
/// modelled) / `+0x15C`; then each lieutenant of `+0xFC`, then of `+0x11C`: the lieutenant himself is taken out
/// of the list (0x4A2910), else his `Lieutenant_drop_hood` ([`drop_hood`]: in practice the first lieutenant's
/// answer ends the walk, so a person under a later lieutenant, or a later lieutenant himself, stays listed:
/// bug GZ1, emulator-checked).
/// The business runners `+0x1BC` are not searched. Returns the lists he was taken out of (empty: none).
pub fn unlink_member(w: &mut World, gang: ObjId, v: ObjId) -> Vec<(ObjId, &'static str)> {
    unlink_member_with(w, gang, v, FIX_GZ1.load(std::sync::atomic::Ordering::Relaxed))
}

static FIX_GZ1: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets the GZ1 fix of [`unlink_member`] (docs/BUGS.md): `Lieutenant_drop_hood`'s `+0x1E0` test the right way
/// round, so a person under any lieutenant (or any lieutenant himself) leaves his list.
pub fn set_fix_gz1(on: bool) {
    FIX_GZ1.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// [`unlink_member`] with the GZ1 fix given (`fix` = false: the original).
pub fn unlink_member_with(w: &mut World, gang: ObjId, v: ObjId, fix: bool) -> Vec<(ObjId, &'static str)> {
    let mut out = Vec::new();
    for f in ["t1a", "t1b", "hoods_a", "hoods_b"] {
        if take(w, gang, f, v) {
            out.push((gang, f));
            return out;
        }
    }
    for f in ["t1f_a", "t1f_b"] {
        for lt in w.obj(gang).child_list(f).to_vec() {
            if lt == v {
                take(w, gang, f, v);
                out.push((gang, f));
                return out;
            }
            if drop_hood(w, lt, v, &mut out, fix) {
                return out;
            }
        }
    }
    out
}

/// What the Prisoners report's Kill / Assault did to one record.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrisonerAction {
    /// The victim died (`+0x55` = 2).
    pub killed: bool,
    /// The lists `Gang_unlink_member` took him out of.
    pub unlinked: Vec<(ObjId, &'static str)>,
    /// The people of his gang whose hostility to the captors rose by 0x40 (0x6D3E70).
    pub hostility: u32,
    /// Assault: the record's `+0x58` was 0, so 0x4A7A10 ran its test; and the victim talked.
    pub talk_tested: bool,
    pub talked: bool,
}

/// The death part of `Captive_kill` 0x4A7D90 (also the end of 0x4A7D00): on the victim's gang `+0x74`
/// [`unlink_member`] and [`crate::gang_week_update::hostility_all`] (captor byte, 0x40), then the victim's vt `+8`
/// ([`crate::actions::retire`], life state 3; he keeps his place in a list 0x6D80A0 did not take him out of), and
/// the record's `+0x55` = 2 ("(Killed)"; the human turn drops the record). A victim without a gang: the original
/// calls both with `ECX` = victim `+0x74` = 0 (disassembly 0x4A7D98 / 0x4A7DA6; 0x6D80A0 first reads `[ECX +
/// 0x488]`: an access violation, an original crash); the port skips them. Narrowed (run 49 d5, 487 saves):
/// kidnap targets need a gang (organiser list 0x13: gang byte != 0xF; AI: the rival gangs' lists) and every squad
/// hood `+0x114` of a 0x1C / 0x1F has `+0x74` (2 773). Run 50 d: the kidnap (0x4E1790, `tick::order_steps4`
/// `squad_taken`) leaves the victim in his gang's lists with `+0x74` kept, so only a later unlink can clear it:
/// `Gang_end`'s release (`succession::release_member`: `+0x74` = 0; a 0x1C / 0x1F is first replaced by a plain-hood
/// copy and retired, so the record then names the retired object) or a fire. Run 50 d4 (code-read): `Gang_end` does
/// reach a held victim: it walks exactly the lists the kidnap left him in, so when the victim's gang ends (an AI
/// gang whose boss dies without a successor) while another gang holds him, he is released (`+0x74` = 0; a 0x1C /
/// 0x1F's retired original has `+0x74` cleared by its HoodBase part too) and the captor's record keeps naming him.
/// A later Kill (or the Assault death 0x4A7D00) then crashes the original; the port's skip keeps the game running
/// (a documented divergence, no save shows it). The fire path is not followed.
fn victim_dies(w: &mut World, gang: ObjId, k: usize, v: ObjId, g: u8, out: &mut PrisonerAction) {
    if let Some(vg) = w.obj(v).link("+0x74").and_then(Ref::obj) {
        let owner = w.obj(v).owner;
        let place = owner.and_then(|(o, f)| w.obj(o).child_list(f).iter().position(|&x| x == v).map(|i| (o, f, i)));
        out.unlinked = unlink_member(w, vg, v);
        out.hostility = crate::gang_week_update::hostility_all(w, vg, g, 0x40);
        crate::actions::retire(w, v);
        if let Some((o, f, i)) = place {
            if !out.unlinked.contains(&(o, f)) && !w.is_removed(o) {
                let ob = w.obj_mut(o);
                match ob.children.iter_mut().find(|c| c.field == f) {
                    Some(c) if !c.ids.contains(&v) => c.ids.insert(i.min(c.ids.len()), v),
                    Some(_) => {}
                    None => ob.children.push(crate::world::ChildList { field: f, ids: vec![v] }),
                }
            }
        }
    } else {
        crate::actions::retire(w, v);
    }
    if let ObjData::Gang(d) = &mut w.obj_mut(gang).data {
        d.paths[k].f_55 = 2;
    }
    out.killed = true;
}

/// `Captive_kill` 0x4A7D90, the Prisoners report's Kill (0x682BB0, single player; then `Samples\ManDie.wav` /
/// `WomenDie.wav` by the victim's sex) on record `k` of gang object `gang`'s list `+0x17C`. None when there is no
/// such record, it is done already (`+0x55` != 0: the report disables the button) or it has no victim.
pub fn kill(w: &mut World, gang: ObjId, k: usize) -> Option<PrisonerAction> {
    let (g, done, v) = record(w, gang, k)?;
    let v = v.filter(|_| done == 0)?;
    let mut out = PrisonerAction::default();
    victim_dies(w, gang, k, v, g, &mut out);
    Some(out)
}

/// The Prisoners report's Assault values (0x682980): the highest fists skill `+0xAD` and the highest intelligence
/// `+0x80` of the organiser's lieutenant slots (`+0x158 + 0x214 i`, i < `+0x138`); 0 without lieutenants.
pub fn assault_values(w: &World, lieutenants: &[ObjId]) -> (u8, u8) {
    let mut best = (0u8, 0u8);
    for &l in lieutenants {
        let fists = match &w.obj(l).data {
            ObjData::T1F(t) => t.base.base.skills[1],
            ObjData::T1C(t) => t.base.skills[1],
            ObjData::Hood(h) => h.skills[1],
            _ => 0,
        };
        let intel = w.obj(l).data.hood_base().map_or(0, |h| h.intelligence);
        best = (best.0.max(fists), best.1.max(intel));
    }
    best
}

/// `Captive_assault` 0x4A7D00(fists, intelligence), the Prisoners report's Assault (single player 0x682980 with
/// [`assault_values`]; then `Samples\Man[Kill]Assault.wav` / `Women[Kill]Assault.wav` by sex and death) on record
/// `k` of gang object `gang`'s list `+0x17C`:
/// 1. the victim's loyalty `+0x9C` -= fists (0 when it is lower; `Hood_change_loyalty` 0x463400);
/// 2. `+0x4C` += 8 + (4 * fists - intelligence) / 32 (signed, rounded toward 0); the weekly `Captive_week` takes 1
///    off while positive;
/// 3. `+0x4C` >= 16 (signed): the victim dies as by Kill; else `Captive_talk` 0x4A7A10, whose test runs only on a
///    record with `+0x58` = 0 ([`World::captive_talked`]: after a load, before the week processing; once per
///    record).
///
/// None when there is no such record, it is done already or it has no victim (the original reads through NULL).
pub fn assault(w: &mut World, gang: ObjId, k: usize, fists: u8, intel: u8) -> Option<PrisonerAction> {
    let (g, done, v) = record(w, gang, k)?;
    let v = v.filter(|_| done == 0)?;
    let mut out = PrisonerAction::default();
    if let Some(h) = crate::actions::hb_mut(&mut w.obj_mut(v).data) {
        h.loyalty = h.loyalty.saturating_sub(fists);
    }
    let t = i32::from(fists) * 4 - i32::from(intel);
    let n = {
        let ObjData::Gang(d) = &mut w.obj_mut(gang).data else { return None };
        let rec = &mut d.paths[k];
        let n = (rec.f_4c as i32).wrapping_add(8 + t / 32);
        rec.f_4c = n as u32;
        n
    };
    if n >= 0x10 {
        victim_dies(w, gang, k, v, g, &mut out);
    } else if w.captive_talked.entry(gang).or_default().insert(v) {
        out.talk_tested = true;
        if talks(w, v, g) {
            out.talked = true;
            talk_effects(w, gang, k, g, v, true, &mut CaptivesWeek::default());
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gz16_only_releases_a_hood_without_a_holder() {
        let Some(dir) = formats::test_game_dir() else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene2.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let gang = w.gangs[0].boss;
        let lt = w.obj(gang).child_list("t1f_a")[0];
        let id = w.obj(lt).child_list("hoods_a")[0];
        let ObjData::Hood(h) = &mut w.obj_mut(id).data else { panic!() };
        h.base.base.base.route = None;
        h.base.flags |= 0x8_0080;
        let before = h.base.flags;
        let flags = |w: &World| w.obj(id).data.hood_base().unwrap().flags;
        release_orphaned_hoods(&mut w);
        assert_eq!(flags(&w), before, "still in a squad");
        crate::actions::attach(&mut w, id, gang, "hoods_b");
        let mut held = w.clone();
        let record = crate::tick::captive::fill(&mut held, id, 1);
        let captor = held.gangs[1].boss;
        crate::tick::captive::push(&mut held, captor, record);
        release_orphaned_hoods(&mut held);
        assert_eq!(flags(&held), before, "another gang holds him");
        let mut jailed = w.clone();
        let police = jailed.lists.t21.unwrap();
        crate::police_week::custody_add(&mut jailed, police, false, id);
        release_orphaned_hoods(&mut jailed);
        assert_eq!(flags(&jailed), before, "in police custody");
        release_orphaned_hoods(&mut w);
        assert_eq!(flags(&w), before & !0x8_0080);
    }
}

#[cfg(test)]
mod gz1_tests {
    use super::*;

    /// BUGS.md GZ1: the original stops at the first lieutenant, so a killed prisoner from a later squad stays in it.
    /// With the fix he leaves whichever squad he is in.
    #[test]
    fn a_killed_prisoner_leaves_the_squad_of_any_lieutenant() {
        let Ok(dir) = formats::GameDir::locate(&[]) else { return };
        let save = formats::save::parse(&dir.read("Scenarios/Scene2.dat").unwrap()).unwrap();
        let base = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let gang = base.gangs[0].boss;
        let lts = base.obj(gang).child_list("t1f_a").to_vec();
        assert!(lts.len() > 1, "Scene 2 gives the player several lieutenants");
        for (i, &lt) in lts.iter().enumerate() {
            let v = base.obj(lt).child_list("hoods_a")[0];
            for fix in [false, true] {
                let mut w = base.clone();
                let out = unlink_member_with(&mut w, gang, v, fix);
                let gone = !w.obj(lt).child_list("hoods_a").contains(&v);
                assert_eq!(gone, fix || i == 0, "lieutenant {i}, fix {fix}");
                assert_eq!(out, if gone { vec![(lt, "hoods_a")] } else { vec![] });
            }
        }
    }
}
