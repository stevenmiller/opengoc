// SPDX-License-Identifier: GPL-3.0-or-later
//! The text builder of the building window, `BuildingWindow_build_text` 0x6B1840, as a pure function of the
//! window fields that `BuildingWindow_refresh` 0x6B10A0 fills (docs/systems/building_window.md "Text builder").
//! Every call of the text-out function 0x6A3380 is one [`Piece`]; the exe strings are kept byte for byte (`\x01`
//! is the original tab, `\n` a line break).

/// Text colours (third argument of 0x6A3380).
pub const COLOR_NORMAL: u8 = 0;
/// Loss lines and underpaid hoods (0xB0).
pub const COLOR_RED: u8 = 0xB0;
/// The person line of a satisfied hood / non-hood (0x15).
pub const COLOR_PERSON: u8 = 0x15;

use formats::tables::exe_news::News;

/// The install's strings (read once; plain fallbacks without an install).
fn exe() -> &'static formats::tables::exe::ExeTexts {
    formats::tables::exe::ExeTexts::install()
}

/// One call of 0x6A3380.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub color: u8,
}

/// `Money_format` 0x6A3C50: "$1,234", negative "-$1,234" (wsprintf "$%i", then "$-" swapped to "-$", then a comma
/// after every third copied character from the right when the next one is a digit).
/// i32::MIN: the original's digit count is 0 (overflow of -v) and it writes before its buffer; not reproduced.
pub fn money(v: i32) -> String {
    let digits = v.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    if v < 0 { format!("-${grouped}") } else { format!("${grouped}") }
}

/// The controller as the header 0x6B4BC0 / pay line show him.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Person {
    /// `"%s %s"` (virtual +0x70(0xF, +0x74(0xF))) or for a hood (type 0x1A..0x1F) the player knows (tile virtual
    /// +0x90) `%s "%s" %s` with the nickname (+0x12C). Built by the caller.
    pub name_line: String,
    /// The bare name (virtual +0x74(0xF)) for the pay line.
    pub name: String,
    /// Type 0x1A..0x1F (0x712D30).
    pub hood: bool,
    /// Weekly wage `i16 +0x7E`.
    pub wage: i16,
    /// 0x603030: wage + 20 < `i16 +0x9A` (red name and wage).
    pub underpaid: bool,
    /// `+0x84 & 0x1F`: the hood's gang (control line 0x6B4D60).
    pub gang: u8,
    /// The control line's colour for gang < 4: [`GANG_COLOURS`] by the gang's display slot (byte `gang` of game
    /// `+0x214`).
    pub colour: u8,
}

/// Table 0x7AF9FC (4 bytes in the exe's .data, read run 49 d4): the palette index of each gang display slot.
pub const GANG_COLOURS: [u8; 4] = [188, 8, 227, 209];

/// The protection line 0x6B4F20 (the last call of 0x6B1840's known-business branch): the tile's owner `+0x1AC`
/// (vt `+0xB0`, the gang the business pays) when it is a hood (0x712D30), and the protection money of the tile
/// `+0x14C` (only with `+0x188`, set for kinds 3 / 5 / 9): vt `+0x134` 0x626D10 = the weekly fee `+0x4E`, vt `+0x13C`
/// 0x626D30 = the arrears `+0x54` (owner play-test 3 P5, run 66 d).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pay {
    /// The owner's `+0x84 & 0x1F`.
    pub gang: u8,
    /// Palette index 0x7AF9FC[game `+0x214 + gang`] (gangs 0..3).
    pub colour: u8,
    pub fee: i16,
    pub arrears: i16,
}

/// The window fields 0x6B1840 reads (offsets in the window object).
#[derive(Clone, Debug, Default)]
pub struct Fields {
    /// `+0x17C` / `+0x180` / `+0x1BC`: kind 10 / 8 / 12 one-liners.
    pub outside: bool,
    pub municipal: bool,
    pub alley: bool,
    /// `+0x1B0` tile kind.
    pub kind: u8,
    /// `+0x150` (virtual +0x5C): the player's gang controls the tile.
    pub active: bool,
    /// `+0x154` (virtual +0x90(player gang)): the player knows the business.
    pub known: bool,
    /// `+0x170`: show the controller (0 when there is none or the gang itself controls it).
    pub show_person: bool,
    /// `+0x148` controller.
    pub person: Option<Person>,
    /// `+0x174` bankrupt, `+0x178` empty (virtuals +0xB8 / +0xDC).
    pub bankrupt: bool,
    pub empty: bool,
    /// `+0x19C`: empty and not known (kinds 2/4 branch).
    pub empty_unknown: bool,
    /// `+0x16C`: kinds 2/3/5/9 have status / market lines (an appears-to-be form for unknown ones).
    pub has_market: bool,
    /// `+0x15C` virtual +0x144 (appearance level), `+0x158` market (0x46F1F0 / 0x4FB880), `+0x160` security
    /// (virtual +0xE4), `+0x164` profit (virtual +0x108), `+0x168` value (virtual +0xE0).
    pub appears: i32,
    pub market: i32,
    pub security: i32,
    pub profit: i32,
    pub value: i32,
    /// `+0x1D4` (virtual +200 == 4) "Setting up", `+0x1B4` (flag 0x40 clear) "Trading", else "Closed".
    pub setting_up: bool,
    pub trading: bool,
    /// Tile byte `+0x54` (kinds 2/4: 10 = the gang's HQ shows "Float", 8 / 2 produce).
    pub sub: u8,
    /// Kinds 2/4, sub 10: the player's gang `+0x514` (cash).
    pub float: i32,
    /// Tile `i32 +0x4C` / `u16 +0x74` (Produced / Dispatched, kinds 2/4 sub 8 or 2).
    pub produced_raw: i32,
    pub dispatched_raw: u16,
    /// Kind 7: `+0x44` of the building (0x55EBD0): 0 soup kitchen, 1 church, 2 orphanage.
    pub charity: i32,
    /// Virtual +200 != 0: (cost, weeks) of the construction (cost by 0x628D10 / 0x6EE4D0 / 0x52D6E0 /
    /// 0x55F530 per kind: plain getters of `+0x60` / `+0x70` / `+0x6C` / `+0x4C`; weeks virtual +0xC0 0x526890 = `+0x35`;
    /// run 50 d decompile, filled by `building_window::fields`).
    pub construction: Option<(i32, u8)>,
    /// The stock table 0x6B51C0 (liquor, stolen goods, counterfeit), [`crate::goods_ledger::window_stock`].
    pub stock: Option<[Option<crate::goods_ledger::Stock>; 3]>,
    /// 0x6B4F20's owner and protection money (kinds 3 / 5 / 9 with a hood owner).
    pub pay: Option<Pay>,
}

fn put(out: &mut Vec<Piece>, text: impl Into<String>, color: u8) {
    out.push(Piece { text: text.into(), color });
}

/// Header 0x6B4BC0 (also the person line of the sack confirmation).
fn header(f: &Fields, out: &mut Vec<Piece>) {
    // The header names whoever runs the place whenever there is one: `+0x170` (show_person) is the *portrait's* flag
    // only. Measured on the original's own window for a gang-controlled tile: `+0x170` = 0 (no portrait) and the
    // header still shows the gang's recorded name, where keying the header on `show_person` gave the
    // nobody-running-it text.
    match &f.person {
        Some(p) => {
            let c = if p.hood && p.underpaid { COLOR_RED } else { COLOR_PERSON };
            put(out, p.name_line.clone(), c);
        }
        None if f.active => put(out, exe().no_controller.clone(), 0),
        None => put(out, exe().unknown_controller.clone(), 0),
    }
}

/// Control line 0x6B4D60 (only for a hood): `gang_names[g]` = game `+0x1FC + 4g` + 700.
fn control(f: &Fields, player: u8, gang_names: &[String], out: &mut Vec<Piece>) {
    let Some(p) = f.person.as_ref().filter(|p| p.hood) else { return };
    let g = p.gang & 0x1F;
    if g == player {
        put(out, exe().news(News::WinControlYou), 0);
    } else if g < 4 {
        // Colour: palette 0x7AF9FC = [0xBC, 8, 0xE3, 0xD1] at `values.g_214` byte g (run 49 f6), `Person::colour`
        // (run 49 d4: the piece carries it; a front end that draws one colour may ignore it).
        let name = gang_names.get(g as usize).map_or("", String::as_str);
        put(out, exe().fmt(News::WinControlOther, &[name]), p.colour);
    }
}

fn paying(f: &Fields, out: &mut Vec<Piece>) {
    if !f.show_person {
        return;
    }
    let Some(p) = f.person.as_ref().filter(|p| p.hood) else { return };
    put(out, exe().fmt(News::WinPaying, &[&p.name]), 0);
    put(out, format!("${}", p.wage), if p.underpaid { COLOR_RED } else { COLOR_PERSON });
    put(out, exe().news(News::WinWeek), 0);
}

/// 0x6B4F20: the rent line with the payer and the weekly amount (colour 0; with arrears a tail naming the debt, colour 0xB0) when
/// the owner is a hood of the player's gang, else the three-part form with the owner gang's name (game
/// `+0x1FC + 4g` + 700, only when set) in its colour; nothing when the person running it is a hood of the owner's
/// gang. `%s` = the controller `+0x148`'s bare name (vt `+0x74(0xF)`). With no controller the original calls a
/// virtual on a null pointer (run 80 h, disassembly: the caller 0x6B233B passes `+0x148` unchecked, every branch of
/// 0x6B4F20 calls its vt `+0x74`): a crash, docs/BUGS.md GU29; here the line is left out.
fn protection(f: &Fields, player: u8, gang_names: &[String], out: &mut Vec<Piece>) {
    let (Some(pay), Some(p)) = (f.pay.as_ref(), f.person.as_ref()) else { return };
    if pay.gang == player {
        if pay.arrears == 0 {
            put(out, exe().fmt(News::WinPayYou, &[&p.name, &pay.fee.to_string()]), 0);
        } else {
            put(out, exe().fmt(News::WinPayArrears, &[&p.name, &pay.fee.to_string(), &pay.arrears.to_string()]), COLOR_ARREARS);
        }
        return;
    }
    if p.hood && p.gang & 0x1F == pay.gang {
        return;
    }
    let Some(name) = gang_names.get(usize::from(pay.gang)).filter(|n| pay.gang < 4 && !n.is_empty()) else { return };
    put(out, exe().fmt(News::WinPayOther, &[&p.name, name, &pay.fee.to_string()]), pay.colour);
}

/// The stock table's lines: three empty ones under the goods' pictures ([`STOCK_PICTURES`]), then crates, space and value.
pub const STOCK_LINES: i32 = 7;
/// `BuildingWindow.spr` frames of liquor, stolen goods and counterfeit with their places from the table's first line.
pub const STOCK_PICTURES: [(usize, i32, i32); 3] = [(0xC, 0x28, 5), (0xE, 0x5A, 10), (0xD, 0x8C, 10)];

/// The empty lines that start the stock table, under its pictures.
pub const STOCK_GAP: &str = "\n\n\n";

/// 0x6B51C0: the goods' pictures (the front end draws them) and three lines with a column for each; a good the place
/// does not deal in leaves its column empty.
fn stock(f: &Fields, out: &mut Vec<Piece>) {
    let Some(s) = &f.stock else { return };
    let row = |id: News, v: &dyn Fn(&crate::goods_ledger::Stock) -> String| {
        let c = [0, 1, 2].map(|g| s[g].as_ref().map_or(String::new(), v));
        exe().fmt(id, &[&c[0], &c[1], &c[2]])
    };
    put(out, STOCK_GAP, 0);
    put(out, row(News::WinCrates, &|g| g.crates.to_string()), 0);
    put(out, row(News::WinSpace, &|g| g.space.to_string()), 0);
    put(out, row(News::WinGoodsValue, &|g| money(g.value)), 0);
}

/// 0x6B4F20's colour of the line with arrears.
const COLOR_ARREARS: u8 = 0xB0;

/// Profit / Broke even / Loss line (Loss shows the negated profit, red).
fn profit(f: &Fields, out: &mut Vec<Piece>) {
    match f.profit {
        p if p > 0 => put(out, exe().fmt(News::WinProfit, &[&money(p)]), 0),
        0 => put(out, exe().news(News::WinBrokeEven), 0),
        p => put(out, exe().fmt(News::WinLoss, &[&money(p.wrapping_neg())]), COLOR_RED),
    }
}

fn value(f: &Fields, out: &mut Vec<Piece>) {
    put(out, exe().fmt(News::WinValue, &[&money(f.value)]), 0);
}

/// Security line; the original appends "\n" over the terminator (blank line after it).
fn security(f: &Fields, out: &mut Vec<Piece>) {
    let s = match f.security {
        0 => News::WinSecNone,
        i32::MIN..=4 => News::WinSecLow,
        5..=8 => News::WinSecMedium,
        9..=14 => News::WinSecHigh,
        _ => News::WinSecVeryHigh,
    };
    put(out, exe().fmt(News::WinSecurity, &[exe().news(s)]) + "\n", 0);
}

/// Status and market lines (only when `+0x16C`).
fn status_market(f: &Fields, out: &mut Vec<Piece>) {
    if !f.has_market {
        return;
    }
    let st = if f.setting_up {
        News::WinStatusSetup
    } else if f.trading {
        News::WinStatusTrading
    } else {
        News::WinStatusClosed
    };
    put(out, exe().news(st), 0);
    let m = match f.market {
        i32::MIN..=69 => News::WinMarketSlumped,
        70..=90 => News::WinMarketPoor,
        91..=109 => News::WinMarketStable,
        110..=129 => News::WinMarketGood,
        _ => News::WinMarketBooming,
    };
    put(out, exe().news(m), 0);
}

fn construction(f: &Fields, out: &mut Vec<Piece>) {
    if let Some((cost, weeks)) = f.construction {
        put(out, exe().fmt(News::WinCost, &[&money(cost)]), 0);
        put(out, exe().fmt(News::WinTime, &[&weeks.to_string()]), 0);
    }
}

/// Empty / bankrupt stop lines of the known branches; true = stop.
fn appears_stop(f: &Fields, out: &mut Vec<Piece>) -> bool {
    if f.empty {
        put(out, exe().empty_appears.clone(), 0);
    } else if f.bankrupt {
        put(out, exe().bankrupt_appears.clone(), 0);
    }
    f.empty || f.bankrupt
}

/// Kind 7 charity line; soup kitchen shows the profit instead.
fn charity(f: &Fields, out: &mut Vec<Piece>, player: u8, names: &[String]) {
    match f.charity {
        0 => {
            control(f, player, names, out);
            profit(f, out);
        }
        1 => put(out, exe().church.clone(), 0),
        2 => put(out, exe().orphanage.clone(), 0),
        _ => {}
    }
}

/// The info text (window mode other than the confirmations 2 / 3 / 5). `player` = game `+0x505`, `gang_names` =
/// the four gang names. The trailing call 0x6B51C0 is the stock table ([`stock`]), 0x6B57C0 the window's height; 0x6B4F20 is the
/// protection line ([`protection`], run 66 d: it was taken for a button call before).
pub fn build(f: &Fields, player: u8, gang_names: &[String]) -> Vec<Piece> {
    let mut out = Vec::new();
    if f.outside {
        put(&mut out, exe().outside_city.clone(), 0);
        return out;
    }
    if f.municipal {
        put(&mut out, exe().municipal.clone(), 0);
        return out;
    }
    if f.alley {
        put(&mut out, exe().alley.clone(), 0);
        return out;
    }
    let k = f.kind;
    let k1359 = matches!(k, 1 | 3 | 5 | 9);
    let k24 = matches!(k, 2 | 4);
    let o = &mut out;
    match (f.active, f.known) {
        (false, false) => {
            if k1359 {
                header(f, o);
                if f.empty {
                    put(o, exe().news(News::WinEmpty), 0);
                } else if f.bankrupt {
                    put(o, exe().bankrupt_is.clone(), 0);
                } else if f.has_market {
                    put(o, exe().news(News::WinAppearsTo), 0);
                    put(o, crate::building_window::appears(f.appears), 0);
                }
            } else if k24 || f.empty_unknown {
                // The original clears +0x170 first: header without the person.
                let g = Fields { show_person: false, ..f.clone() };
                header(&g, o);
                put(o, exe().news(News::WinEmpty), 0);
            } else if k == 6 {
                // Header only when +0x1C0 (always 1 past the specials).
                put(o, exe().warehouse.clone(), 0);
            } else if k == 7 {
                header(f, o);
                if f.empty {
                    put(o, exe().empty_appears.clone(), 0);
                } else if f.bankrupt {
                    put(o, exe().bankrupt_appears.clone(), 0);
                } else {
                    match f.charity {
                        0 => put(o, exe().soup_kitchen.clone(), 0),
                        1 => put(o, exe().church.clone(), 0),
                        2 => put(o, exe().orphanage.clone(), 0),
                        _ => {}
                    }
                }
            }
        }
        (false, true) => {
            header(f, o);
            if appears_stop(f, o) {
                return out;
            }
            if k1359 || k24 {
                control(f, player, gang_names, o);
                profit(f, o);
                value(f, o);
                security(f, o);
                status_market(f, o);
                protection(f, player, gang_names, o);
                stock(f, o);
            } else if k == 6 {
                control(f, player, gang_names, o);
                profit(f, o);
                put(o, exe().news(News::WinWarehouseBoss), 0);
                stock(f, o);
            } else if k == 7 {
                charity(f, o, player, gang_names);
            }
        }
        (true, true) => {
            header(f, o);
            let pay = if k24 { f.sub != 10 } else { true };
            if pay && (k1359 || k24 || k == 6 || k == 7) {
                paying(f, o);
            }
            // 0x6B4D60 comes before the empty / bankrupt stop for kinds 1/3/5/9 and 2/4, after it for 6 / 7.
            if k1359 || k24 {
                control(f, player, gang_names, o);
            }
            if appears_stop(f, o) {
                return out;
            }
            if k1359 {
                profit(f, o);
                value(f, o);
                if k != 9 {
                    security(f, o);
                }
                status_market(f, o);
                construction(f, o);
                stock(f, o);
            } else if k24 {
                if f.sub == 10 {
                    put(o, exe().fmt(News::WinFloat, &[&money(f.float)]), 0);
                } else {
                    profit(f, o);
                }
                value(f, o);
                security(f, o);
                if f.has_market {
                    status_market(f, o);
                    if f.sub == 8 {
                        put(o, exe().fmt(News::WinProduced, &[&((f.produced_raw + 99) / 100).to_string()]), 0);
                        put(o, exe().fmt(News::WinDispatched, &[&((i32::from(f.dispatched_raw) + 99) / 100).to_string()]), 0);
                    }
                    if f.sub == 2 {
                        put(o, exe().fmt(News::WinProduced, &[&((f.produced_raw + 99) / 100).to_string()]), 0);
                        put(o, exe().fmt(News::WinDispatched, &[&(f.dispatched_raw / 100).to_string()]), 0);
                    }
                }
                construction(f, o);
                stock(f, o);
            } else if k == 6 {
                control(f, player, gang_names, o);
                profit(f, o);
                construction(f, o);
                stock(f, o);
            } else if k == 7 {
                charity(f, o, player, gang_names);
                construction(f, o);
            }
        }
        // Active but not known: the original returns without text (header not drawn either).
        (true, false) => {}
    }
    out
}

/// Sack confirmation (mode 5): header, the question with the name line, a question mark.
pub fn confirm_sack(f: &Fields) -> Vec<Piece> {
    let mut out = Vec::new();
    header(f, &mut out);
    put(&mut out, exe().news(News::WinSack), 0);
    if let Some(p) = &f.person {
        put(&mut out, p.name_line.clone(), 0);
    }
    put(&mut out, "?", 0);
    out
}

/// The pieces joined, `\x01` shown as a space (front end / tests).
pub fn plain(pieces: &[Piece]) -> String {
    pieces.iter().map(|p| p.text.replace('\x01', " ")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_format() {
        assert_eq!(money(0), "$0");
        assert_eq!(money(999), "$999");
        assert_eq!(money(1000), "$1,000");
        assert_eq!(money(1234567), "$1,234,567");
        assert_eq!(money(-5), "-$5");
        assert_eq!(money(-123456), "-$123,456");
        assert_eq!(money(-1234), "-$1,234");
    }

    #[test]
    fn own_business() {
        if !formats::test_install_present() {
            eprintln!("skipped: no game install (the text and tables come from it)");
            return;
        }
        let f = Fields {
            kind: 3,
            active: true,
            known: true,
            profit: -250,
            value: 12000,
            security: 5,
            has_market: true,
            trading: true,
            market: 100,
            ..Default::default()
        };
        let t = plain(&build(&f, 0, &[]));
        assert_eq!(
            t,
            "You don't have anyone running this business.Loss:     $250\nValue:     $12,000\nSecurity:     Medium\n\nStatus:     Trading\nMarket:     Stable\n"
        );
    }

    #[test]
    fn rival_unknown() {
        if !formats::test_install_present() {
            eprintln!("skipped: no game install (the text and tables come from it)");
            return;
        }
        let f = Fields { kind: 9, has_market: true, appears: 8, ..Default::default() };
        assert_eq!(plain(&build(&f, 0, &[])), "Don't know who's running this place, boss.Business appears to be good.");
    }

    /// 0x6B4F20 (owner play-test 3 P5): the protection line at the end of a known business we do not run.
    #[test]
    fn protection_line() {
        if !formats::test_install_present() {
            eprintln!("skipped: no game install (the text and tables come from it)");
            return;
        }
        let keeper = Person { name: "Smith".into(), ..Default::default() };
        let names: Vec<String> = ["Us", "Rivals", "", "Others"].iter().map(|s| s.to_string()).collect();
        let base = Fields { kind: 3, known: true, person: Some(keeper.clone()), ..Default::default() };
        let line = |pay: Pay| {
            let f = Fields { pay: Some(pay), ..base.clone() };
            build(&f, 0, &names).last().map(|p| (p.text.clone(), p.color)).unwrap()
        };
        assert_eq!(line(Pay { gang: 0, colour: 1, fee: 40, arrears: 0 }), ("\nSmith is paying you $40 a week.\n".into(), 0));
        assert_eq!(
            line(Pay { gang: 0, colour: 1, fee: 40, arrears: 80 }),
            ("\nSmith is paying you $40 a week and owes you $80.\n".into(), 0xB0)
        );
        assert_eq!(line(Pay { gang: 1, colour: 8, fee: 25, arrears: 5 }), ("\nSmith is paying Rivals $25 a week.\n".into(), 8));
        // a gang without a name, a keeper who is the owner gang's own hood, no owner: no line
        let none = |f: Fields| !plain(&build(&f, 0, &names)).contains("is paying");
        assert!(none(Fields { pay: Some(Pay { gang: 2, colour: 0, fee: 9, arrears: 0 }), ..base.clone() }));
        let hood = Person { hood: true, gang: 1, ..keeper };
        assert!(none(Fields { pay: Some(Pay { gang: 1, colour: 8, fee: 9, arrears: 0 }), person: Some(hood), ..base.clone() }));
        assert!(none(base.clone()));
        // the appears-empty stop comes first
        assert!(none(Fields { empty: true, pay: Some(Pay { gang: 0, colour: 0, fee: 9, arrears: 0 }), ..base }));
    }

    /// 0x6B51C0: the table comes last, seven lines high, with an empty column for a good the place does not deal in; a
    /// place that only appears to be something does not show it.
    #[test]
    fn stock_table() {
        use crate::goods_ledger::Stock;
        let goods = Some([Some(Stock { crates: 2, space: 8, value: 150 }), None, Some(Stock { crates: 0, space: 10, value: 0 })]);
        let f = Fields { kind: 3, active: true, known: true, has_market: true, stock: goods, ..Default::default() };
        let t = build(&f, 0, &[]);
        let table: String = t[t.len() - 4..].iter().map(|p| p.text.as_str()).collect();
        assert_eq!(table.matches('\n').count() as i32, STOCK_LINES - 1);
        let rows: Vec<Vec<&str>> = table.split('\n').skip(4).map(|r| r.split("\u{1}\u{1}\u{1}").skip(1).collect()).collect();
        assert_eq!(rows, [["2", "", "0"], ["8", "", "10"], ["$150", "", "$0"]]);
        let without = build(&Fields { stock: None, ..f.clone() }, 0, &[]);
        assert_eq!(without.len() + 4, t.len());
        let outside = |g: &Fields| build(g, 0, &[]).len();
        let unknown = Fields { active: false, known: false, ..f };
        assert_eq!(outside(&unknown), outside(&Fields { stock: None, ..unknown.clone() }));
    }
}
