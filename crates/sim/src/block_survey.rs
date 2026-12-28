// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional accountant field work. Not an original order. Use the ordinary route codec
//! (including its goals, phase and queue position) with a distinct port-only type.
use crate::{
    business_week as bw,
    world::{ObjId, World},
};

pub const ORDER: u8 = 0xfe;
const TAG: u8 = 0x2B;

#[derive(Default, Clone, Debug, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Book {
    /// Loading in original mode keeps the archive but does not run surveys.
    pub dormant: bool,
    /// Remains available for week-end feedback even if the staff route is cleared.
    pub status: Option<Status>,
    pub incidents: Vec<Incident>,
    pub reports: Vec<Report>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visit {
    pub block: u32,
    /// Comparison only, sampled at issue. The hood is not assigned or paid by this order.
    pub skills: Option<[u8; 2]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Incident {
    pub week: u32,
    pub block: u32,
    pub order: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Report {
    pub week: u32,
    pub block: u32,
    pub band: u8,
    /// Frozen at completion, including names. Never look up a later owner when reopening.
    pub text: String,
}

pub fn enabled(w: &World) -> bool {
    w.city_rules.evaluate_block && !w.surveys.dormant
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub enum Status {
    Pending,
    Cancelled,
    Arrested,
}

/// Called just before the weekly staff reset. The route itself holds the visit,
/// so a dropped route can never pay out, even after saving and loading.
pub fn week_end(w: &mut World) -> Option<Result<Visit, &'static str>> {
    let status = w.surveys.status.take()?;
    if !enabled(w) {
        return None;
    }
    let acc = w
        .gangs
        .get(w.values.g_505 as usize)
        .and_then(|g| w.obj(g.boss).child_list("t1a").first())
        .copied();
    let arrested = acc
        .and_then(|id| w.obj(id).data.hood_base())
        .is_some_and(|h| h.flags & 0x80 != 0);
    Some(match status {
        Status::Cancelled => Err("Block visit cancelled."),
        _ if arrested || status == Status::Arrested => Err("No report: accountant arrested."),
        _ => match acc {
            Some(id) if available(w, id) => crate::tick::accountant_orders::visited(w, id)
                .ok_or("No report: could not reach the block."),
            _ => Err("No report: accountant unavailable."),
        },
    })
}

pub fn available(w: &World, acc: ObjId) -> bool {
    let Some(g) = w.gangs.get(w.values.g_505 as usize) else {
        return false;
    };
    w.obj(g.boss).child_list("t1a").first() == Some(&acc)
        && w.obj(acc).link("+0x74").and_then(|r| r.obj()) == Some(g.boss)
        && w.obj(acc)
            .data
            .hood_base()
            .is_some_and(|h| h.flags & 0x180080 == 0)
}

/// On original-mode load, discard only the optional visits, not audits behind
/// them. Queue references are indexed by position, not order serial.
pub fn cancel_visits(w: &mut World, acc: ObjId) {
    w.surveys.status = None;
    let obj = w.obj_mut(acc);
    let crate::world::ObjData::T1A(a) = &mut obj.data else {
        return;
    };
    let current = &mut a.base.base.base.route;
    if current.as_ref().is_some_and(|r| r.head.f_10 == ORDER) {
        *current = None;
        obj.links.retain(|l| !l.field.starts_with("route."));
    }
    let q = &mut a.base.routes;
    for i in (0..q.len()).rev() {
        if q[i].head.f_10 != ORDER {
            continue;
        }
        q.remove(i);
        obj.links.retain_mut(|l| {
            if l.field.starts_with("routes_88.") {
                if l.at[0] == i as u32 {
                    return false;
                }
                if l.at[0] > i as u32 {
                    l.at[0] -= 1;
                }
            }
            true
        });
    }
    if q.is_empty() && current.is_none() {
        a.f_10c = 0;
    }
}

/// The City Plan selects blocks. Prefer the clicked tile, otherwise the first known
/// outer building or lot in that block. Never select a concealed centre operation.
pub fn target(w: &World, x: i32, y: i32) -> Option<(i16, i16)> {
    let (bx, by) = (x.div_euclid(5) * 5, y.div_euclid(5) * 5);
    std::iter::once((x, y))
        .chain((1..=3).flat_map(|j| (1..=3).map(move |i| (bx + i, by + j))))
        .filter(|&(x, y)| {
            (1..=3).contains(&(x - bx)) && (1..=3).contains(&(y - by)) && (x - bx, y - by) != (2, 2)
        })
        .map(|(x, y)| crate::gang_intel::slot_anchor(w, x, y))
        .find(|&(x, y)| crate::gang_bits::knows_at(w, x, y, w.values.g_505 as usize))
        .map(|(x, y)| (x as i16, y as i16))
}

pub fn issue(
    w: &mut World,
    acc: ObjId,
    tile: (i16, i16),
    skills: Option<[u8; 2]>,
    serial: &mut i16,
) -> bool {
    use crate::tick::{accountant_orders, people};
    if !enabled(w) || !available(w, acc) || target(w, tile.0.into(), tile.1.into()) != Some(tile) {
        return false;
    }
    let mut next = *serial;
    let mut head = people::new_order(&mut next);
    head.f_10 = ORDER;
    head.f_11 = 1;
    head.pos_14 = formats::save::objects::Pos {
        x: tile.0,
        y: tile.1,
        f_4: 48,
        f_5: 48,
    };
    head.pos_4a = head.pos_14.clone(); // keep the selected site when +14 becomes the street destination
    if let Some([a, b]) = skills {
        head.f_12 = 1;
        head.f_48 = a;
        head.f_49 = b;
    }
    if !accountant_orders::give_order(w, acc, &mut head, None, &mut next).queued {
        return false;
    }
    w.surveys.status = Some(Status::Pending);
    *serial = next;
    true
}

/// This rule gives the player a record of their own successful attacks and attacks on
/// shops they control. No police files, unrelated rival activity or inferred land losses.
pub(crate) fn incident(w: &mut World, actor: u8, pos: crate::behaviour::Pos, order: u8) {
    if !enabled(w) {
        return;
    }
    let Some((bi, k)) = crate::building_window::tile_index(w, pos.x, pos.y) else {
        return;
    };
    let (bi, k) = crate::tile_sale::virtual_tile(w, bi, k);
    let player = w.values.g_505;
    if actor != player && crate::week::tile_controller(w, bi, k).1 != Some(player as usize) {
        return;
    }
    let week = w.week();
    w.surveys
        .incidents
        .retain(|i| week.saturating_sub(i.week) <= 1);
    w.surveys.incidents.push(Incident {
        week,
        block: bi as u32,
        order,
    });
}

/// Same citywide ratio as the building window (0x46F1F0). Not an income input.
pub fn market(w: &World, ty: u8) -> Option<i32> {
    let r = w.game.economy.businesses.get(ty as usize)?;
    (r.i_58[0] as i32)
        .wrapping_mul(100)
        .checked_div(r.i_58[3] as i32)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Estimate {
    pub income: [i16; 2],
    pub costs: i16,
}

/// Weekly settlement for an open new shop, without stock. Business_setup (0x6268D0)
/// adds 0x40 to supply and rolls efficiency from 80 through 120. Count one additional
/// controlled business for the cost percentage, without changing any actual holding.
pub fn estimate(w: &World, ty: u8, land: u8, [skill_af, skill_b5]: [u8; 2]) -> Option<Estimate> {
    let e = &w.game.economy;
    let r = e.businesses.get(ty as usize)?;
    let band = crate::legal_business::band(land);
    let base = *e.running_costs.get(band)?.get(r.b_3c[9] as usize)?;
    let land_income = *e.income_groups.get(band)?.get(r.profit_group as usize)?;
    let share = crate::week::share(r, Some(w.values.g_505), w.gang_bytes()).checked_add(1)?;
    let div = (r.i_58[3] as i32).checked_add(0x40)?;
    if share <= 0 || e.market_share.is_empty() || div <= 0 || div.checked_mul(10000).is_none() {
        return None;
    }
    let ctrl = bw::Controller::Hood {
        skill_af,
        skill_b5,
        bonus: 0,
    };
    let costs = bw::legal_costs(ctrl, false, base, r.b_3c[6], 0, share, &e.market_share);
    let income = [80, 120].map(|size| {
        bw::legal_income(
            true,
            false,
            ctrl,
            &bw::LegalIncomeIn {
                land_income,
                size,
                div,
                mult: r.i_58[0] as i32,
                add: r.b_3c[8],
                econ_pct: e.e_6c,
                stock68: 0,
                stock66: 0,
            },
        )
        .income
    });
    Some(Estimate { income, costs })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city_rules::CityRules;

    #[test]
    fn optional_reports_round_trip_and_skip_truncated_data() {
        for rules in [CityRules::CLASSIC, CityRules::STANDARD, CityRules::HARDER] {
            assert!(!rules.evaluate_block);
        }
        let mut fan = None;
        CityRules::STANDARD.append(&mut fan);
        Book::default().append(&mut fan);
        assert_eq!(fan, None);
        CityRules::EASIER.append(&mut fan);
        let mut book = Book::default();
        book.incidents.push(Incident {
            week: 6,
            block: 1,
            order: 27,
        });
        book.reports.push(Report {
            week: 7,
            block: 1,
            band: 4,
            text: "test".into(),
        });
        book.append(&mut fan);
        let raw = fan.unwrap();
        assert_eq!(CityRules::read(&raw), CityRules::EASIER);
        assert_eq!(Book::read(&raw, false), book);
        assert!(Book::read(&raw[..raw.len() - 1], false).reports.is_empty());
    }

    #[test]
    fn comparison_uses_the_weekly_model_and_known_incidents_only() {
        let Ok(dir) = formats::GameDir::locate(&[]) else {
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap());
        let me = w.values.g_505;
        let (bi, k, ty) = w
            .game
            .city
            .blocks
            .iter()
            .enumerate()
            .find_map(|(bi, b)| {
                b.tiles.iter().enumerate().find_map(|(k, t)| {
                    let formats::save::city::TileBody::Kind3 { k3, .. } = &t.body else {
                        return None;
                    };
                    (t.a == -1
                        && k3.b_44 != 0x96
                        && crate::week::tile_controller(&w, bi, k).1.is_none())
                    .then_some((bi, k, k3.b_44))
                })
            })
            .unwrap();
        let land = w.game.city.blocks[bi].b_68;
        let (x, y) = crate::tick::building_attack::map_pos(&w, bi, k);
        let pos = crate::behaviour::Pos {
            x,
            y,
            sx: 48,
            sy: 48,
        };
        incident(&mut w, me, pos, 21);
        assert!(w.surveys.incidents.is_empty());
        w.city_rules.evaluate_block = true;
        incident(&mut w, me ^ 1, pos, 27);
        assert!(w.surveys.incidents.is_empty());
        incident(&mut w, me, pos, 21);
        assert_eq!(w.surveys.incidents[0].block, bi as u32);
        let skills = [31, 46];
        let expected = |w: &World| {
            let e = &w.game.economy;
            let r = &e.businesses[ty as usize];
            let ctrl = bw::Controller::Hood {
                skill_af: skills[0],
                skill_b5: skills[1],
                bonus: 0,
            };
            let i = usize::from(land >> 4);
            let income = [80, 120].map(|size| {
                bw::legal_income(
                    true,
                    false,
                    ctrl,
                    &bw::LegalIncomeIn {
                        land_income: e.income_groups[i][r.profit_group as usize],
                        size,
                        mult: r.i_58[0] as i32,
                        div: r.i_58[3] as i32 + 64,
                        add: r.b_3c[8],
                        econ_pct: e.e_6c,
                        stock68: 0,
                        stock66: 0,
                    },
                )
                .income
            });
            let costs = bw::legal_costs(
                ctrl,
                false,
                e.running_costs[i][r.b_3c[9] as usize],
                r.b_3c[6],
                0,
                crate::week::share(r, Some(me), w.gang_bytes()) + 1,
                &e.market_share,
            );
            Estimate { income, costs }
        };
        assert_eq!(estimate(&w, ty, land, skills), Some(expected(&w)));
        w.game.economy.businesses[ty as usize].i_58[3] += 64;
        assert_eq!(estimate(&w, ty, land, skills), Some(expected(&w)));
        w.game.economy.businesses[ty as usize].i_58[3] = 0;
        assert_eq!(market(&w, ty), None);
    }
}

impl Book {
    /// One length-delimited record per snapshot or known incident. v1 header:
    /// version, kind, week, block, land band or order, then optional UTF-8 report.
    pub fn append(&self, fan: &mut Option<Vec<u8>>) {
        let mut put = |kind: u8, week: u32, block: u32, value: u8, text: &str| {
            let v = fan.get_or_insert_with(Vec::new);
            v.push(TAG);
            v.extend_from_slice(&(11 + text.len() as u32).to_le_bytes());
            v.extend_from_slice(&[1, kind]);
            v.extend_from_slice(&week.to_le_bytes());
            v.extend_from_slice(&block.to_le_bytes());
            v.push(value);
            v.extend_from_slice(text.as_bytes());
        };
        if let Some(status) = self.status {
            put(
                2,
                0,
                0,
                match status {
                    Status::Pending => 0,
                    Status::Cancelled => 1,
                    Status::Arrested => 2,
                },
                "",
            );
        }
        for i in &self.incidents {
            put(0, i.week, i.block, i.order, "");
        }
        for r in &self.reports {
            put(1, r.week, r.block, r.band, &r.text);
        }
    }

    pub fn read(mut bytes: &[u8], dormant: bool) -> Self {
        let mut b = Self {
            dormant,
            ..Self::default()
        };
        while bytes.len() >= 5 {
            let tag = bytes[0];
            let len = u32::from_le_bytes(bytes[1..5].try_into().unwrap()) as usize;
            bytes = &bytes[5..];
            let Some(d) = bytes.get(..len) else { break };
            bytes = &bytes[len..];
            if tag != TAG || len < 11 || d[0] != 1 {
                continue;
            }
            let week = u32::from_le_bytes(d[2..6].try_into().unwrap());
            let block = u32::from_le_bytes(d[6..10].try_into().unwrap());
            match d[1] {
                0 if len == 11 && matches!(d[10], 21 | 27 | 28) => b.incidents.push(Incident {
                    week,
                    block,
                    order: d[10],
                }),
                2 if len == 11 && !dormant => {
                    b.status = match d[10] {
                        0 => Some(Status::Pending),
                        1 => Some(Status::Cancelled),
                        2 => Some(Status::Arrested),
                        _ => None,
                    }
                }
                1 if (1..=16).contains(&d[10]) => {
                    if let Ok(text) = std::str::from_utf8(&d[11..]) {
                        b.reports.push(Report {
                            week,
                            block,
                            band: d[10],
                            text: text.into(),
                        });
                    }
                }
                _ => {}
            }
        }
        b
    }
}
