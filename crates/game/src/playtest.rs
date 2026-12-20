// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless balance playtest rows (stage 5 step 6, docs/status/stage5-step6.md): `game ... --week-stats <file>`
//! writes one TSV row per gang at the start and after every weekly turn, so a run of a few weeks can be judged
//! without a window: cash, income, wages, hoods, businesses, arrests and the week's bankruptcies. Display and
//! measurement only: it reads the world and changes nothing.

use crate::session::Session;
use sim::world::{ObjData, World};

pub const HEADER: &str = "start\tweek\tgang\trole\talive\tcash\tincome\twages\thoods\twanted\tarrested\towned\tcontrolled\tbankruptcies\n";

/// The live hood-type objects of gang `g`: (all, wanted, arrested).
fn hoods(w: &World, g: u8) -> (u32, u32, u32) {
    let mut r = (0, 0, 0);
    for o in &w.objects {
        let Some(h) = o.data.hood_base() else { continue };
        if (h.flags & 0x1F) as u8 != g || !matches!(o.data.life_state(), Some(0) | None) {
            continue;
        }
        if !matches!(o.class.type_id(), Some(0x1A..=0x1F)) {
            continue;
        }
        r.0 += 1;
        r.1 += u32::from(h.flags & 0x40 != 0);
        r.2 += u32::from(h.flags & 0x80 != 0);
    }
    r
}

/// The rows of the world's state now: `start` names the run, `week` the weekly turns done so far.
pub fn rows(s: &Session, start: &str, week: u32) -> String {
    let w = &s.world;
    let items = sim::week::tally_items(w);
    let bankruptcies = s.last_report.as_ref().map_or(0, |r| r.counts.businesses_cleared);
    let mut out = String::new();
    for i in 0..w.gangs.len() {
        let ObjData::Gang(g) = &w.obj(w.gangs[i].boss).data else { continue };
        let (n, wanted, arrested) = hoods(w, i as u8);
        let owned = items.iter().filter(|t| t.1 == Some(i as u8)).count();
        let controlled = items.iter().filter(|t| t.2 == Some(i as u8)).count();
        let role = if sim::week::gang_is_ai(w, i) { "ai" } else { "player" };
        let income = i64::from(g.legal_income as i32) + i64::from(g.illegal_income as i32) + i64::from(g.other_income as i32);
        out += &format!(
            "{start}\t{week}\t{i}\t{role}\t{}\t{}\t{income}\t{}\t{n}\t{wanted}\t{arrested}\t{owned}\t{controlled}\t{bankruptcies}\n",
            u8::from(sim::week::gang_alive(w, i)),
            g.cash as i32,
            g.wages as i32,
        );
    }
    out
}
