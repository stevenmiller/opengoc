// SPDX-License-Identifier: GPL-3.0-or-later
//! Shop accounts for a close we observed. A later save only has the gang totals.
use super::{business_sheet, money, Category, Entry, Level, Place, Relation, World};
use sim::incidents::ShopPosting;
use std::collections::BTreeMap;

#[derive(Default, Debug, PartialEq)]
struct Account {
    profit: Option<i32>,
    bank: Option<i32>,
    paid: i32,
    skim: i32,
}

fn accounts(me: usize, postings: impl Iterator<Item = ShopPosting>) -> BTreeMap<Place, Account> {
    let mut out = BTreeMap::<Place, Account>::new();
    for posting in postings {
        match posting {
            // A neutral shop can finish trading before we buy it. Keep its bank change
            // only for comparison with the list of businesses we now run.
            ShopPosting::Close { at, gang, profit, bank_change, direct } if gang == Some(me) || bank_change.is_some() => {
                let a = out.entry(at).or_default();
                a.profit = Some(profit);
                a.bank = bank_change;
                if direct { a.paid = a.paid.wrapping_add(profit); }
            }
            ShopPosting::Payment { at, gang, paid, skimmed } if gang == me => {
                let a = out.entry(at).or_default();
                a.paid = a.paid.wrapping_add(paid);
                a.skim = a.skim.wrapping_add(skimmed);
            }
            _ => {}
        }
    }
    out
}

pub(in crate::incident) fn receipts(w: &World, me: usize, postings: impl Iterator<Item = ShopPosting>) -> Vec<Entry> {
    let mut out = Vec::new();
    let ledger = accounts(me, postings);
    if ledger.is_empty() || me >= w.gang_count() || !sim::week::gang_alive(w, me) { return out; }
    let gang = sim::week::gang_data(w, me);
    let rows = business_sheet::rows(w, me);
    for (legal, title, income) in [(true, "Legal shop takings", gang.legal_income), (false, "Racket takings", gang.illegal_income)] {
        let shops = rows.iter().filter(|r| {
            r.relation != Relation::Protected && !r.hq() && if legal { matches!(r.kind, 3 | 9) } else { r.kind == 2 }
        }).map(|r| {
            let at = (i32::from(r.x), i32::from(r.y));
            (at, sim::news::tile_name(w, at.0, at.1), ledger.get(&at))
        });
        out.extend(statement(title, income as i32, shops));
    }
    out
}

fn statement<'a>(title: &str, income: i32, shops: impl Iterator<Item = (Place, String, Option<&'a Account>)>) -> Vec<Entry> {
    let mut pages = Vec::new();
    let mut page = Entry::new(Level::Routine, Category::Money, title);
    let mut total = 0i32;
    // Put exceptions first. The usual case needs one figure, with the same number as the map.
    let mut shops: Vec<_> = shops.collect();
    let in_full = |a: Option<&Account>| a.is_some_and(|a| a.profit == Some(a.paid) && a.skim == 0 && a.bank.is_none());
    shops.sort_by_key(|s| in_full(s.2));
    let mut headed = false;
    for (at, name, account) in shops {
        if page.detail.len() + name.len() + 320 >= super::super::storage::TEXT && !page.places.is_empty() {
            pages.push(page);
            page = Entry::new(Level::Routine, Category::Money, format!("{title} (continued)"));
            headed = false;
        }
        let label = format!("{}. {name}", page.places.len() + 1);
        page = page.at([at]);
        if let Some(a) = account {
            total = total.wrapping_add(a.paid);
            if in_full(account) {
                if !headed {
                    page = page.line("Profit or loss passed to the gang");
                    headed = true;
                }
                page = page.line(format!("{label}\t{}", money(a.paid)));
                continue;
            }
            page = page.line(label);
            if let Some(profit) = a.profit {
                page = page.line(format!("Trading profit\t{}", money(profit)));
            } else {
                page = page.line("No trading figure recorded");
            }
            if let Some(change) = a.bank.filter(|&n| n != 0) {
                let what = if change > 0 { "Kept by shop" } else { "Shop bank change" };
                page = page.line(format!("{what}\t{}", money(change)));
            }
            if a.skim != 0 { page = page.line(format!("Skimmed\t{}", money(a.skim))); }
            page = page.line(format!("Paid to gang\t{}", money(a.paid)));
        } else {
            page = page.line(label).line("No payment recorded");
        }
    }
    if !page.places.is_empty() {
        page = page.line(format!("From these businesses\t{}", money(total)));
        if total != income {
            page = page.line(format!("Other entries\t{}", money(income.wrapping_sub(total))));
        }
        pages.push(page.line(format!("Gang earnings\t{}", money(income))));
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    use ShopPosting::{Close, Payment};

    #[test]
    fn recording_a_week_leaves_the_accounts_generators_and_save_unchanged() {
        let Some(g) = formats::test_game_dir() else { eprintln!("skip: needs a scenario"); return };
        let mut plain = crate::Session::new_game(&g, "Scene1.dat").unwrap();
        plain.journal = None;
        let mut observed = plain.clone();
        observed.journal = Some(Box::default());
        let state = |s: &crate::Session| {
            let gang = sim::week::gang_data(&s.world, s.player());
            ((gang.cash, gang.legal_income, gang.illegal_income),
             s.world.rng.seed, s.world.crt, crate::crt::main_of(&s.world),
             canonical::hash(&crate::save_out::file_bytes_copy(s).unwrap()))
        };
        let start = crate::crt::main_of(&plain.world);
        plain.end_week();
        let expected = state(&plain);
        crate::crt::set_main(start);
        observed.end_week();
        assert_eq!(state(&observed), expected);
        let entries = &observed.journal.as_ref().unwrap().entries;
        assert!(entries.iter().any(|e| matches!(e.title.as_str(), "Legal shop takings" | "Racket takings")));
    }

    #[test]
    fn taking_over_after_the_close_keeps_the_old_profit_in_the_shop() {
        use formats::save::city::TileBody;
        let Some(g) = formats::test_game_dir() else { eprintln!("skip: needs a scenario"); return };
        let mut s = crate::Session::new_game(&g, "Scene1.dat").unwrap();
        let me = s.player();
        let w = &mut s.world;
        let boss = w.gangs[me].boss;
        let mut recorder = sim::incidents::Recorder::default();
        for bi in 0..w.game.city.blocks.len() {
            recorder.capture(|| sim::week::block_week_single(w, bi));
            let Some(post @ Close { at, profit, .. }) = recorder.drain_shops().find(|post|
                matches!(post, Close { profit, bank_change: Some(delta), .. } if *profit > 0 && profit == delta)
            ) else { continue };
            let (b, k) = sim::building_window::tile_index(w, at.0 as i16, at.1 as i16).unwrap();
            assert!(matches!(w.game.city.blocks[b].tiles[k].body, TileBody::Kind3 { .. } | TileBody::Kind9 { .. }));
            let before = sim::week::gang_data(w, me).legal_income;
            assert!(sim::tile_controller::set_controller(w, b, k, Some(boss)));
            let pages = receipts(w, me, std::iter::once(post));
            let page = pages.iter().find(|e| e.places.contains(&at)).unwrap();
            assert!(page.detail.contains(&format!("Kept by shop\t{}", money(profit))));
            assert!(page.detail.contains(&format!("Paid to gang\t{}", money(0))));
            assert_eq!(sim::week::gang_data(w, me).legal_income, before);
            return;
        }
        panic!("no trading shop with a bank deposit");
    }

    #[test]
    fn shop_bank_manager_and_gang_are_separate() {
        let ledger = accounts(0, [
            Close { at: (1, 2), gang: None, profit: 41, bank_change: Some(41), direct: false },
            Close { at: (3, 4), gang: Some(0), profit: 23, bank_change: None, direct: false },
            Payment { at: (3, 4), gang: 0, paid: 20, skimmed: 3 },
            Close { at: (5, 6), gang: Some(0), profit: -4, bank_change: None, direct: true },
            Payment { at: (3, 4), gang: 1, paid: 700, skimmed: 5 },
            Close { at: (7, 8), gang: Some(1), profit: 733, bank_change: None, direct: true },
        ].into_iter());
        assert_eq!(ledger.len(), 3);
        let shops = ledger.iter().map(|(&pos, a)| (pos, "Test shop".into(), Some(a)));
        let pages = statement("Test", 19, shops);
        assert_eq!(pages.len(), 1);
        let page = &pages[0];
        assert_eq!(page.places, [(1, 2), (3, 4), (5, 6)]);
        assert!(!page.detail.contains("\n\n"), "a blank label clears the preceding figure");
        for (label, value) in [
            ("Kept by shop", 41), ("Paid to gang", 0), ("Paid to gang", 20), ("Skimmed", 3),
            ("3. Test shop", -4), ("From these businesses", 16), ("Other entries", 3), ("Gang earnings", 19),
        ] {
            assert!(page.detail.lines().any(|s| s == format!("{label}\t{}", money(value))), "{}", page.detail);
        }
    }

    #[test]
    fn a_long_statement_keeps_every_address_and_total() {
        let a = Account { profit: Some(3), paid: 3, ..Default::default() };
        let pages = statement("Test", 600, (0..200).map(|x| ((x, 1), "Test business".into(), Some(&a))));
        assert!(pages.len() > 1);
        assert_eq!(pages.iter().map(|e| e.places.len()).sum::<usize>(), 200);
        assert_eq!(pages.iter().map(|e| e.detail.matches("Test business").count()).sum::<usize>(), 200);
        assert!(pages.iter().all(|e| e.detail.contains("Profit or loss passed to the gang")));
        assert!(pages.last().unwrap().detail.ends_with(&money(600)));
    }
}
