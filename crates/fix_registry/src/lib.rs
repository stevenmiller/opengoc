// SPDX-License-Identifier: GPL-3.0-or-later
//! Stable IDs shared by the launcher, game and command-line tools (docs/BUGS.md).
//!
//! **Individual fixes** lists corrections to original mistakes: Recommended ones start on,
//! Optional and Experimental ones start off. **Extras** lists interface conveniences, each with its own
//! default. **Game Rules** are saved balance choices made in the game, not launcher rows.
//! Their IDs remain valid for tools and old configurations. Mods are separate packages.
//! Keep registry order and IDs stable for `--keep-bug` and `--fix-bug`.

/// Where a fix is listed for players.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    AiGangs,
    Combat,
    Economy,
    GangsAndHoods,
    PoliceAndCourts,
    Street,
    CityAndBuildings,
    Interface,
    GameAndSaves,
}

impl Group {
    /// Every area, in the order the launcher shows them.
    pub const ALL: [Group; 9] = [
        Group::Combat,
        Group::PoliceAndCourts,
        Group::Economy,
        Group::Interface,
        Group::AiGangs,
        Group::Street,
        Group::GangsAndHoods,
        Group::CityAndBuildings,
        Group::GameAndSaves,
    ];

    /// The area's name for players.
    pub const fn label(self) -> &'static str {
        match self {
            Group::AiGangs => "AI gangs",
            Group::Combat => "Combat",
            Group::Economy => "Economy",
            Group::GangsAndHoods => "Gangs and hoods",
            Group::PoliceAndCourts => "Police and courts",
            Group::Street => "Street",
            Group::CityAndBuildings => "City and buildings",
            Group::Interface => "Interface",
            Group::GameAndSaves => "Game and saves",
        }
    }
}

/// The Incident Book is useful on its own. Private intelligence is an explicit cheat.
pub const INCIDENT_BOOK: &str = "GU50";
pub const FULL_INTELLIGENCE: &str = "GU51";

/// The name of the launcher's group for [`Kind::Experimental`] fixes.
pub const EXPERIMENTAL_LABEL: &str = "Experimental";

/// What a switch is by default (see the module comment).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Recommended,
    Optional,
    Experimental,
    Extra,
    Rule,
}

/// One switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fix {
    /// The docs/BUGS.md id (upper case), as `--keep-bug` / `--fix-bug` take it.
    pub id: &'static str,
    pub group: Group,
    /// One plain sentence for players: what the fix changes (no game text, no table values).
    pub line: &'static str,
    pub kind: Kind,
    default_on: bool,
    /// Kept out of the launcher and player docs while it is unfinished; `--fix-bug ID` still turns it on.
    hidden: bool,
}

impl Fix {
    /// On when the player changes nothing.
    pub const fn on_by_default(&self) -> bool {
        self.default_on
    }

    /// Offered in the launcher's list (every kind but [`Kind::Rule`], and no hidden switch).
    pub const fn player_switch(&self) -> bool {
        !matches!(self.kind, Kind::Rule) && !self.hidden
    }

    /// Kept out of the launcher while unfinished: only `--fix-bug ID` (or `fix_bugs` in opengoc.toml) turns it on.
    pub const fn is_hidden(&self) -> bool {
        self.hidden
    }

    /// This switch, hidden from players (see [`Fix::is_hidden`]).
    const fn hidden(self) -> Fix {
        Fix { hidden: true, ..self }
    }

    pub const fn experimental(&self) -> bool {
        matches!(self.kind, Kind::Experimental)
    }

    /// The launcher group's name: the area, or [`EXPERIMENTAL_LABEL`].
    pub const fn group_label(&self) -> &'static str {
        if self.experimental() {
            EXPERIMENTAL_LABEL
        } else {
            self.group.label()
        }
    }
}

const fn on(id: &'static str, group: Group, line: &'static str) -> Fix {
    Fix { id, group, line, kind: Kind::Recommended, default_on: true, hidden: false }
}

/// An opt-in variant listed alongside the fix it modifies.
const fn optional(id: &'static str, group: Group, line: &'static str) -> Fix {
    Fix { id, group, line, kind: Kind::Optional, default_on: false, hidden: false }
}

/// An opt-in fix, off by default.
const fn experimental(id: &'static str, group: Group, line: &'static str) -> Fix {
    Fix { id, group, line, kind: Kind::Experimental, default_on: false, hidden: false }
}

/// Construct an Extra. The launcher also uses this for its separate wheel setting.
pub const fn extra(default_on: bool, id: &'static str, group: Group, line: &'static str) -> Fix {
    Fix { id, group, line, kind: Kind::Extra, default_on, hidden: false }
}

const fn rule(default_on: bool, id: &'static str, group: Group, line: &'static str) -> Fix {
    Fix { id, group, line, kind: Kind::Rule, default_on, hidden: false }
}

use Group::*;

/// Every switch, in the game's registry order (docs/BUGS.md "Switches (front end)" lists them in this order).
pub const FIXES: &[Fix] = &[
    on("GA1", AiGangs, "Rival gangs base their diplomacy on how the other gang really feels about them."),
    on("GN1", AiGangs, "Rival gangs measure the distance to another gang's territory correctly."),
    on("GL1", PoliceAndCourts, "A trial that ends without a verdict releases the accused instead of jailing him."),
    on("G4", GameAndSaves, "A free game checks the right rival gangs when it tests for a loss."),
    on("GU49", GameAndSaves, "Continue loads your most recent weekly autosave."),
    on("G5", Interface, "The Hall of Fame wealth table has its mistyped entry corrected."),
    // Off by default (owner, 2026-12-22): certain, but it changes every new hood's skills from week one (PR 191).
    rule(false, "G1", GangsAndHoods, "New hoods get the skills named by the original display-order character table."),
    rule(false, "GDON", CityAndBuildings, "Schools and hospitals take donations."),
    on("G7", GangsAndHoods, "New gang members get their fear from the fear setting, not from hostility."),
    on("GC1", Combat, "Blasts and fires also reach people on the neighbouring tiles, once each."),
    experimental("GC2", Combat, "Twin pistols use their own hit and damage tables when available."),
    on("K7", Economy, "One business kind uses its own record for its extra costs and profit shares."),
    experimental("GJ1", Street, "Cars use their own lane to claim a crossing on multi-lane roads."),
    on("GS1", Street, "Hoods look around for targets on time, as their goal intends."),
    on("GT1", GangsAndHoods, "A pool hood who is on fire burns to death instead of burning on."),
    on("GB2", Street, "Hoods stop adding sightings once their list of four is full."),
    on("GQ1", Street, "When a street squad splits, its new leader can keep the original rally point."),
    on("GB3", Street, "A hood who loses sight of someone updates the right gang's count."),
    on("GO5", PoliceAndCourts, "Intimidating a witness can really scare him off the case."),
    on("GP4", PoliceAndCourts, "Police can pick a lone ordinary hood as a target."),
    on("GL8", PoliceAndCourts, "New crimes after loading a save no longer reuse existing case numbers."),
    on("GP5", PoliceAndCourts, "Areas shared by several gangs keep the police patrols already sent there."),
    on("GX2", PoliceAndCourts, "FBI escorts without an assigned case check FBI cases for the prisoner and squad."),
    on("GP6", PoliceAndCourts, "A dead FBI leader's car is handed on only once."),
    on("GU3", Interface, "Swap mode on the organiser's lieutenants page works."),
    on("GA2", AiGangs, "Rival gangs hire guards by the same skill they choose them by."),
    on("GA3", AiGangs, "A rival gang no longer plans to attack itself."),
    on("GA4", AiGangs, "Rival gangs pick one attack plan that matches their stance."),
    on("GA29", AiGangs, "Legal business setup quotes use the running cost of the business being built."),
    on("GA5", AiGangs, "A rival gang's robbery plan can no longer crash the game when targets are few."),
    on("GA6", AiGangs, "Rival gangs get the weapons they pay for and hand them out correctly."),
    on("GA7", AiGangs, "Rival gangs decide whether they need money from the full amounts."),
    on("GA10", AiGangs, "Rival gangs count the men their territory gives them correctly."),
    on("GA12", AiGangs, "Rival gangs rank and staff the jobs they plan correctly."),
    on("GA15", AiGangs, "Rival gangs give their best weapons to their most exposed members first."),
    // Off by default (owner, 2026-12-21): with it, rivals raid far more than in the original (discussion 15).
    rule(false, "GA16", AiGangs, "Rival gangs can find businesses to rob."),
    rule(false, "GRDON", AiGangs, "Rival gangs donate now and then."),
    rule(false, "GRBRIBE", AiGangs, "Rival gangs with money to spare bribe the police chief more often."),
    rule(false, "GRCARS", AiGangs, "Rival gangs leave the cars they buy at their different buildings."),
    on("GA17", AiGangs, "Rival gangs also look at the blocks on the map's first row and column."),
    on("GA22", AiGangs, "Rival gangs search for information near their target, not in the map corner."),
    on("GA23", AiGangs, "Rival gangs' patrols also cover the map's first column."),
    on("GO3", AiGangs, "Rival gangs really retry an area order that did not work."),
    on("G9", Economy, "High casino earnings no longer turn into a loss."),
    on("G8", Economy, "A gangster running a business no longer skims last week's amount again."),
    on("GE1", CityAndBuildings, "A newspaper office hides only the nearby news, not a whole side of the map."),
    on("GE6", CityAndBuildings, "The newspaper's crime column lists each killing once."),
    on("GP1", PoliceAndCourts, "Detectives keep the witnesses who would testify."),
    on("GP2", PoliceAndCourts, "Detectives check every witness, not every other one."),
    on("GA14", AiGangs, "Rival gangs no longer set up a goal they already have."),
    on("GA19", AiGangs, "Rival gangs check that a new headquarters or hideaway is unknown to others."),
    on("GA21", AiGangs, "Rival gangs no longer add a new protection goal every turn."),
    on("GX4", CityAndBuildings, "Docks check the right block when testing whether an area is covered."),
    on("GX5", CityAndBuildings, "Each inner tile of a big building gets its own map position."),
    on("GL2", PoliceAndCourts, "Closing a court case releases every accused, not every other one."),
    on("GL3", PoliceAndCourts, "A convicted lieutenant or gangster really goes to jail."),
    on("GW7", GameAndSaves, "Police routes forget deleted cars at week end instead of waiting for a reload."),
    on("GW5", GameAndSaves, "Deleted crime events are cleared from gang lists, so a reload plays on the same."),
    on("OD1", Economy, "A finished order credits the gang with the takings actually handed over."),
    on("GU4", Interface, "Squad hood cards show the prison and captive marks."),
    on("GP7", PoliceAndCourts, "Detectives listed after a dissolved one still do their weekly work."),
    experimental("GA25", AiGangs, "Rivals judge illegal business profits independently of unrelated legal businesses."),
    on("GA26", AiGangs, "Rival gangs explore the whole map height when they plan a business attack."),
    on("GL4", PoliceAndCourts, "A judge elected mayor no longer costs another judge his candidacy."),
    on("GA27", AiGangs, "A rival gang's week-long plan without a leader can no longer crash the week start."),
    on("GB9", Street, "FBI escort cars turn to face the direction they drive."),
    on("GM3", Street, "Line of sight uses the right coordinates for its target."),
    on("GX7", PoliceAndCourts, "An FBI arrest team stays in its truck until it reaches its stop."),
    on("GZ1", GangsAndHoods, "A prisoner who is killed is taken out of his gang."),
    on("GU2", Interface, "The sounds of women's organiser actions play."),
    on("GU9", Interface, "Retrying a bomb order takes the bomb correctly, and cancelling returns it."),
    on("GU10", Interface, "Interrogating a prisoner who knows nothing shows an empty list safely."),
    on("G6", Economy, "Goods deliveries no longer repeat the previous allocation at a closed business."),
    on("GU12", Interface, "Each of the accountant's order cards shows its own order."),
    on("GW8", Street, "Attacks on buildings under construction no longer leave a block stuck in full view."),
    on("GY1", Street, "A gang group no longer sends a busy member to a crime scene."),
    experimental("GO1", GangsAndHoods, "Lieutenants consider nearer destinations first when choosing a starting office."),
    on("GA9", AiGangs, "A rival gang's jury tampering picks a real juror."),
    on("GX9", GangsAndHoods, "A breakaway gang takes the first free gang slot."),
    on("GX10", PoliceAndCourts, "FBI leaders listed after a dissolved one still do their weekly work."),
    on("GX11", Combat, "A killed person is removed from the tile he is really listed on."),
    on("GL5", PoliceAndCourts, "Officials answer your lawyer's bribe with the right reply."),
    on("GX12", Economy, "A demolished business with no manager leaves its owner's property list."),
    on("NC1", CityAndBuildings, "New cities: a refused civic building no longer upsets the later spacing."),
    on("NC2", CityAndBuildings, "New cities: the FBI head's fear of each gang is set as intended."),
    on("GW10", GangsAndHoods, "When a gangster is dropped, his squad goes back to the gang's pool."),
    on("GU13", Interface, "Protection job cards show the level stored with the order."),
    on("GU14", Interface, "You can no longer buy information about your own gang."),
    on("GX13", PoliceAndCourts, "Elections count a lieutenant-run illegal business for the right gang."),
    on("GE4", PoliceAndCourts, "A guilty plea closes its own case and leaves the other suspects under investigation."),
    on("GU15", Interface, "The recruit list for the second hood category is complete and correct."),
    on("GU16", Interface, "The recruit-to-team button no longer stays drawn pressed."),
    on("GU18", Interface, "Typing in a list selects the first entry that matches."),
    on("GU19", Interface, "The building window's pay editor keeps a wage within its range."),
    on("GU20", Interface, "Hidden staff buttons on another gang's business no longer work."),
    on("GL6", PoliceAndCourts, "An official your lawyer drops leaves your payroll."),
    on("GP8", PoliceAndCourts, "The FBI also investigates the illegal businesses it used to ignore."),
    experimental("GW1", GangsAndHoods, "Vacancies can go to available lawyers and accountants who have lost their workplace."),
    on("GW12", GangsAndHoods, "A hood hired by one gang leaves every other gang's recruit list."),
    on("GU22", Interface, "City plan buttons are no longer left pressed after a map spread."),
    on("GU23", Interface, "The business set-up panel works while a map spread is open."),
    on("GU24", Interface, "A squad portrait that is not shown can no longer be dragged."),
    on("GU25", Interface, "Clipboard lists refresh while the organiser is open."),
    on("GU27", Interface, "The recruit page's category tab matches the candidate cards."),
    on("GU28", Interface, "The lieutenant panel matches the selected report tab."),
    on("GZ3", GameAndSaves, "Saves made while an arrest is under way stay readable by the original game."),
    on("GA11", AiGangs, "Rival gangs price a prosecutor's bribe as the prosecutor's, not the judge's."),
    on("GA13", AiGangs, "Rival gangs no longer skip a plan step right after another one finishes."),
    on("GB4", Street, "Hoods no longer count a person they already know again and again."),
    experimental("GB6", Street, "Hoods can find a target on foot even if their gang recently spotted them."),
    on("GB7", Combat, "A gangster who spots another gang judges that gang, not himself."),
    on("GB8", Combat, "A gangster whose hood dies faces the officer there, not the dead hood."),
    on("GW6", GangsAndHoods, "Every squad member gets his weekly pay and loyalty check after a desertion."),
    on("GM2", Street, "Route planning reports no route when the starting building has no usable door."),
    on("GK1", Street, "Passers-by walk to their fourth stop instead of a random place."),
    on("GX1", GangsAndHoods, "A breakaway gang inherits all the remaining vehicles, not just one."),
    on("GQ10", Combat, "A shot or an attack no longer stalls the rest of the squad for a moment."),
    on("GQ6", Street, "Leaving a car preserves the walking steps queued before the vehicle goal."),
    on("GQ4", Street, "A squad joins and leaves an arrest or body scene together with its leader."),
    on("GR4", Street, "Vehicles reject unfinished routes that would send them in circles at the map edge."),
    on("GT2", GameAndSaves, "The week can end even if the game clock wraps around during it."),
    rule(true, "GL9", PoliceAndCourts, "The witness bar follows the Game Rules page (a rule, not a player switch)."),
    on("GL10", PoliceAndCourts, "An arrested hood named in an open police case is tried; others on it become wanted."),
    optional("GL12", PoliceAndCourts, "With GL10, an arrest still leads to trial without making free partners wanted."),
    on("GL11", PoliceAndCourts, "Your lawyer can bribe the detectives working on your gang's cases."),
    extra(true, "GU30", Interface, "The kill card says whether a rival hood is a lieutenant or a gangster."),
    on("GE5", CityAndBuildings, "Court news names the accused and the victim separately."),
    extra(true, "GU31", Interface, "Hovering an order or skill explains which ratings it uses."),
    extra(true, "GU32", Interface, "In a wide view the interface fills the screen's height (UI scale Auto)."),
    on("GU33", Interface, "Long clipboard and business lists page fully, show a count and scroll."),
    on("GU34", Interface, "A held protection level arrow stops at the lowest and highest level."),
    on("GU35", Interface, "The clipboard's list of businesses that refused protection shows last week."),
    extra(true, "GU36", Interface, "Help windows add OpenGOC's longer explanation below the original line."),
    on("GU38", Interface, "Squad promotion stops when all lieutenant tabs are full."),
    on("GU39", Interface, "Accepting a neutral recruit is not reported as a desertion."),
    extra(false, "GU40", Interface, "Drag a corner to enlarge the business list, map legend or Tagged Characters window."),
    on("GM4", Street, "People walking along a kerb are drawn on the pavement, not the road."),
    on("GP9", PoliceAndCourts, "Dropping one case no longer frees someone held or wanted on another."),
    on("GP10", PoliceAndCourts, "Killing a shopkeeper draws police suspicion once, not twice."),
    on("GU41", Interface, "The investigating list stops showing detectives after their work on your case ends."),
    on("GU42", Interface, "The lawyer tells investigations from wanted notices, and calls a waiting case pending."),
    on("GU44", Interface, "The clipboard lists judges and DAs on your cases only while the cases are open."),
    extra(false, "GU43", Interface, "Recruit page, Hoods tab: click a skill to list the best hoods first; click again to reset."),
    on("GX16", GangsAndHoods, "A breakaway gang no longer starts with negative money or weapons."),
    on("GX17", GangsAndHoods, "Hoods who follow a breakaway gang carry its gang mark, not their old gang's."),
    on("GX18", CityAndBuildings, "A bombed lot can be bought and built on again once it is cleared."),
    extra(false, "GU45", Interface, "Show shop accounts, market, cover and a table of good fronts."),
    // Hidden for 0.2.17 (owner, 2026-12-28): to be expanded into a wiki-style guide first.
    extra(false, "GU47", Interface, "A Little Black Book in the organiser explains fronts, raids, jobs and lieutenants.").hidden(),
    extra(false, "GU48", Interface, "Change the screen size during a game, on the organiser's Game Options page."),
    extra(false, "GU50", Interface, "Incident Book (N). See attacks, losses and other trouble you may have missed."),
    extra(false, "GU51", Interface, "Full Intelligence (CHEAT). Show hidden reports in GU50 for debugging."),
    extra(true, "GU52", Interface, "Wheel scrolling for Tagged Characters and debug reports. Arrows and W/S page reports."),
    extra(true, "GU53", Interface, "Restart the current generated city with its opening roster, even after New City."),
    extra(true, "GU54", Interface, "Allow spaces, digits and supported punctuation in the three leader name fields."),
    extra(false, "GU55", Interface, "Show what is known about unpaid protection and which orders to try next."),
    extra(false, "GU56", Interface, "Show rival personalities in Diplomacy. Hover over a name for a hint."),
    extra(false, "GU57", Interface, "Enhanced Diplomacy (by mikeyslo). Show rival hostility and last week’s change."),
    on("GZ16", GangsAndHoods, "Hoods no one holds no longer stay marked as kidnapped."),
    experimental("GW15", CityAndBuildings, "A smashed or torched shop opens again once its owner has repaired it."),
    experimental("GW16", GameAndSaves, "New saves keep each block's building count and minimum land value in the right places."),
    experimental("GU46", GangsAndHoods, "Lieutenants can target squealers at closed shops with Assault, Intimidate and Kill."),
    rule(false, "GTIP", PoliceAndCourts, "No squealer tips: people who dislike a gang no longer tip off the police."),
    experimental("GO6", Economy, "Protection collectors skip businesses marked empty."),
    experimental("GO7", Economy, "Pay only the land price when buying premises that become an empty lot."),
    experimental("GC5", Combat, "A squad beaten in a street Assault abandons its orders and returns to headquarters."),
];

/// The ids of [`FIXES`], in its order (the game's `SWITCHES`).
pub const IDS: [&str; FIXES.len()] = {
    let mut out = [""; FIXES.len()];
    let mut i = 0;
    while i < FIXES.len() {
        out[i] = FIXES[i].id;
        i += 1;
    }
    out
};

/// The switch with this id (case-insensitive).
pub fn find(id: &str) -> Option<&'static Fix> {
    FIXES.iter().find(|f| f.id.eq_ignore_ascii_case(id.trim()))
}

/// The longest player line the launcher's list is sized for (characters).
pub const MAX_LINE_CHARS: usize = 90;

/// The launcher's groups for a list of fixes: each area of [`Group::ALL`] that has a player switch (registry order
/// inside), then [`EXPERIMENTAL_LABEL`] with every experimental fix whatever its area (empty when there is none).
pub fn player_groups(fixes: &'static [Fix]) -> Vec<(&'static str, Vec<&'static Fix>)> {
    let mut out: Vec<(&'static str, Vec<&'static Fix>)> = Group::ALL
        .iter()
        .map(|g| {
            let rows = fixes.iter().filter(|f| f.player_switch() && !f.experimental() && f.group == *g).collect();
            (g.label(), rows)
        })
        .filter(|(_, rows): &(_, Vec<_>)| !rows.is_empty())
        .collect();
    out.push((EXPERIMENTAL_LABEL, fixes.iter().filter(|f| f.experimental()).collect()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_fix_has_a_unique_id_a_line_and_an_area() {
        let mut seen = BTreeSet::new();
        for f in FIXES {
            assert!(seen.insert(f.id), "{} is registered twice", f.id);
            assert!(!f.id.is_empty() && f.id.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()), "{:?}", f.id);
            let line = f.line.trim();
            assert!(!line.is_empty(), "{} has no player line", f.id);
            assert_eq!(line, f.line, "{}: no leading or trailing spaces", f.id);
            assert!(!line.contains(['\n', '\r', '\t']), "{}: one line", f.id);
            assert!(line.chars().count() <= MAX_LINE_CHARS, "{}: the line is longer than {MAX_LINE_CHARS}", f.id);
            assert!(line.ends_with('.'), "{}: a sentence ends with a full stop", f.id);
            assert!(line.chars().next().is_some_and(char::is_uppercase), "{}: a sentence starts with a capital", f.id);
            assert!(Group::ALL.contains(&f.group), "{}: its area is not shown", f.id);
            assert!(!f.group.label().is_empty());
            assert_eq!(find(&f.id.to_ascii_lowercase()).map(|g| g.id), Some(f.id));
        }
        assert_eq!(IDS.len(), FIXES.len());
        assert!(IDS.iter().zip(FIXES).all(|(id, f)| *id == f.id));
        assert!(find("ZZ9").is_none());
    }

    #[test]
    fn gl12_is_optional_under_police_and_courts() {
        let fix = find("GL12").unwrap();
        assert_eq!(fix.group, Group::PoliceAndCourts);
        assert_eq!(fix.group_label(), Group::PoliceAndCourts.label());
        assert!(fix.player_switch() && !fix.on_by_default());
    }

    #[test]
    fn defaults_and_player_switches() {
        let ids = |kind| FIXES.iter().filter(|f| f.kind == kind).map(|f| f.id).collect::<Vec<_>>();
        assert_eq!(ids(Kind::Rule), ["G1", "GDON", "GA16", "GRDON", "GRBRIBE", "GRCARS", "GL9", "GTIP"]);
        assert_eq!(ids(Kind::Extra), ["GU30", "GU31", "GU32", "GU36", "GU40", "GU43", "GU45", "GU47", "GU48", "GU50", "GU51", "GU52", "GU53", "GU54", "GU55", "GU56", "GU57"]);
        let off = FIXES.iter().filter(|f| !f.on_by_default() && !f.experimental()).map(|f| f.id).collect::<Vec<_>>();
        assert_eq!(off, ["G1", "GDON", "GA16", "GRDON", "GRBRIBE", "GRCARS", "GL12", "GU40", "GU43", "GU45", "GU47", "GU48", "GU50", "GU51", "GU55", "GU56", "GU57", "GTIP"]);
        let book = find("GU47").expect("GU47 stays known to the game");
        assert!(book.is_hidden() && !book.player_switch() && !book.on_by_default());
        assert_eq!(FIXES.iter().filter(|f| f.is_hidden()).map(|f| f.id).collect::<Vec<_>>(), ["GU47"]);
        assert!(ids(Kind::Experimental).contains(&"GU46"));
        assert!(ids(Kind::Experimental).contains(&"GO6"));
        assert!(ids(Kind::Experimental).contains(&"GO7"));
        assert!(ids(Kind::Experimental).contains(&"GC5"));
        assert!(ids(Kind::Experimental).contains(&"GW15"));
        assert!(ids(Kind::Experimental).contains(&"GW16"));
        assert!(find("GX18").unwrap().on_by_default());
        assert!(FIXES.iter().filter(|f| f.experimental()).all(|f| !f.on_by_default()));
    }

    #[test]
    fn experimental_fixes_land_in_their_own_group() {
        static TEST: &[Fix] = &[
            on("AA1", Combat, "A."),
            experimental("AA2", Combat, "B."),
            on("AA3", Interface, "C."),
            rule(true, "AA4", Combat, "D."),
            experimental("AA5", Street, "E."),
        ];
        let groups = player_groups(TEST);
        let names: Vec<_> = groups.iter().map(|(n, rows)| (*n, rows.iter().map(|f| f.id).collect::<Vec<_>>())).collect();
        assert_eq!(names, [("Combat", vec!["AA1"]), ("Interface", vec!["AA3"]), (EXPERIMENTAL_LABEL, vec!["AA2", "AA5"])]);
        assert!(!TEST[1].on_by_default() && TEST[1].player_switch() && TEST[1].group_label() == EXPERIMENTAL_LABEL);
        assert!(TEST[3].on_by_default() && !TEST[3].player_switch());
        // the real table: every player switch is in exactly one group, the experimental group is last
        let groups = player_groups(FIXES);
        assert_eq!(groups.last().map(|(n, _)| *n), Some(EXPERIMENTAL_LABEL));
        let listed: usize = groups.iter().map(|(_, rows)| rows.len()).sum();
        assert_eq!(listed, FIXES.iter().filter(|f| f.player_switch()).count());
    }
}
