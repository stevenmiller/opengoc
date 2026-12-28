// SPDX-License-Identifier: GPL-3.0-or-later
//! The weekly newspaper's text (and the building window's and the message log's list titles), read from the installed `selected executable` by virtual address (see [`super::exe`]).
//!
//! One entry per distinct string the paper prints: its address and a plain fallback written here (used when the exe
//! is missing or has another version; never the original's wording). A fallback has the same `%` directives as the
//! string it stands for, in the same order, because the exe text is accepted only when its directives match
//! (`%s` text, `%i` / `%d` number, `%%` a percent sign): a different version that moved a string cannot then feed the
//! builders a format with the wrong arguments. Nothing here is a copy of the original's text.

macro_rules! news_table {
    ($($(#[$m:meta])* $id:ident = $va:literal, $fb:literal;)*) => {
        /// The paper's strings (index into [`NEWS_TABLE`] and `ExeTexts::news`).
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[repr(u8)]
        pub enum News {
            $($(#[$m])* $id),*
        }
        /// (virtual address, fallback) per [`News`] id, in id order.
        pub const NEWS_TABLE: &[(u32, &str)] = &[$(($va, $fb)),*];
    };
}

news_table! {
    // section names, in the order of the paper's tooltips
    SecBusiness = 0x7A_2554, "Business";
    SecLaw = 0x7A_2564, "Police";
    SecCrimes = 0x7A_2574, "Crime";
    SecCharity = 0x7A_257C, "Charity";
    SecDeaths = 0x7A_258C, "Obituaries";
    SecPolitics = 0x7A_2594, "Politics";
    // what a crime report calls a victim, in the order of the exe's list
    RolePolice = 0x7A_25A4, "Officer of the law";
    RoleFbi = 0x7A_25B0, "Federal agent";
    RoleJudge = 0x7A_25BC, "Magistrate";
    RoleAttorney = 0x7A_25C4, "Defence lawyer";
    RoleBusinessMan = 0x7A_25D0, "Businessman";
    RoleBusinessWoman = 0x7A_25E0, "Businesswoman";
    RolePriest = 0x7A_25F0, "Clergyman";
    RoleReporter = 0x7A_25F8, "Journalist";
    RoleAccountant = 0x7A_2604, "Bookkeeper";
    RoleLawyer = 0x7A_2610, "Counsel";
    RoleGangster = 0x7A_2618, "Hoodlum";
    RoleGangLeader = 0x7A_2624, "Crime boss";
    RoleMayor = 0x7A_2630, "City leader";
    RolePoliceChief = 0x7A_2638, "Head of police";
    RoleFbiDirector = 0x7A_2648, "Head of federal agents";
    RoleEditor = 0x7A_2658, "Paper editor";
    RoleInformant = 0x7A_2660, "Tipster";
    RoleMan = 0x7A_266C, "Person";
    RoleWoman = 0x7A_2670, "Lady";
    /// A person with a nickname: first name, nickname, surname.
    NameNick = 0x7A_27C8, "%s <%s> %s";
    // what an arrest item calls a crime event
    CrimeBombing = 0x7A_2824, "a bomb attack %s %s";
    CrimeDeath = 0x7A_2838, "the killing of %s";
    CrimeArson = 0x7A_2848, "a fire set %s %s";
    // crime reports and raids
    ReportKilledAt = 0x7A_29CC, "%s was killed %s %s";
    ReportKilled = 0x7A_29DC, "%s was killed %s";
    ReportExplosionDeath = 0x7A_29EC, "%s died in a blast %s, %s";
    ReportBomb = 0x7A_2A08, "A bomb went off %s %s";
    ReportFireDeath = 0x7A_2A1C, "%s died in a blaze %s, %s";
    ReportFire = 0x7A_2A34, "A blaze broke out %s";
    RaidNobody = 0x7A_2A44, "Federal agents shut an illegal business %s";
    RaidArrest = 0x7A_2A74, "Federal agents shut an illegal business  %s. Someone was taken in";
    // arrests
    ArrestTip = 0x7A_2ACC, "Acting on a tip about %s, %s was arrested";
    ArrestPlain = 0x7A_2B00, "%s was arrested over %s";
    ArrestHead = 0x7A_2B28, "CRIME BOSS ARRESTED!";
    ArrestSub = 0x7A_2B40, "%s HELD ON QUESTIONABLE CHARGES!";
    // court cases (verdict 1 / 2 / 3): the joined form, the single-person form, and the headlines
    CourtJoinedInnocent = 0x7A_2B74, " was cleared of ";
    CourtInnocent = 0x7A_2BA0, "%s was cleared of %s";
    CourtInnocentHead = 0x7A_2BCC, "BOSS WALKS FREE!";
    CourtInnocentSub = 0x7A_2BE8, "%s RELEASED, PROSECUTION CALLED FALSE!";
    CourtJoinedGuilty = 0x7A_2C1C, " was convicted of ";
    CourtGuilty = 0x7A_2C34, "%s was convicted of %s";
    CourtGuiltyHead = 0x7A_2C4C, "BOSS CONVICTED!";
    CourtGuiltySub = 0x7A_2C60, "%s JAILED!";
    CourtJoinedDropped = 0x7A_2C74, " saw the case dropped over ";
    CourtDropped = 0x7A_2C94, "%s saw the case dropped over %s";
    CourtDroppedNobody = 0x7A_2CB4, "The case over %s was dropped";
    CourtDroppedHead = 0x7A_2CD0, "BOSS CASE FALLS APART!";
    CourtDroppedSub = 0x7A_2CE8, "%s GOES FREE!";
    // mayoral lines
    MayorTarget = 0x7A_2CF4, "Mayor names '%s' as the top target for action";
    MayorSlamsHead = 0x7A_2D3C, "MAYOR ATTACKS GANGS";
    MayorSlamsSub = 0x7A_2D50, "CITY HALL PLEDGES TO CLEAR OUT \"UNWANTED ELEMENTS\"";
    PollLevel = 0x7A_2D80, "%s and %s are level";
    PollAhead = 0x7A_2D94, "%s is %i points up on %s in a poll";
    ReelectedItem = 0x7A_2DBC, "Mayor %s was re-elected";
    ReelectedHead = 0x7A_2DE0, "MAYOR KEEPS THE JOB!";
    ReelectedSub = 0x7A_2DF4, "%s STAYS ON FOR ANOTHER TERM!";
    NewMayorItem = 0x7A_2E18, "%s took office as the new mayor this week";
    NewMayorHead = 0x7A_2E74, "A NEW MAYOR TAKES OVER!";
    NewMayorSub = 0x7A_2E8C, "%s WINS THE VOTE!";
    NewChiefItem = 0x7A_2EB0, "%s took over as police chief this week";
    NewFbiItem = 0x7A_2F10, "%s took over as head of the federal agents this week";
    // appeals, donations, take-overs, constructions
    Appeal = 0x7A_2F70, "%s appeals for money to improve life in the district of %s";
    Donation = 0x7A_2FBC, "%s gives $%i to good causes";
    TakeOver = 0x7A_2FF8, "%s, located %s, was bought by %s";
    Construction = 0x7A_303C, "%s finished a building this week %s %s";
    // deaths
    DeathsHeader = 0x7A_3068, "Deaths of the past week";
    WarlordHead = 0x7A_30B0, "WARLORD KILLED!";
    WarlordExplosion = 0x7A_30C4, "%s KILLED IN A BLAST ON %s";
    WarlordFire = 0x7A_30E0, "%s KILLED IN A BLAZE ON %s";
    WarlordGunfight = 0x7A_30F8, "%s KILLED IN A SHOOTOUT ON %s";
    WarlordStreet = 0x7A_3114, "%s DIED ON %s";
    DeathExplosion = 0x7A_3124, "%s, died in the blast %s %s";
    DeathFire = 0x7A_3148, "%s, died in the blaze %s %s";
    DeathIncidentAt = 0x7A_3168, "%s, died in the event %s %s";
    DeathIncident = 0x7A_318C, "%s, died in the event %s";
    // election items (kinds 15..18): item, headline, sub-headline
    RaceEntersItem = 0x7A_31AC, "%s joins the race for mayor";
    RaceEntersHead = 0x7A_31F4, "BOSS JOINS MAYORAL RACE";
    RaceEntersSub = 0x7A_3210, "%s SAYS HE WANTS TO SERVE";
    RaceStraightItem = 0x7A_3238, "%s says the crime life is over";
    RaceStraightHead = 0x7A_3260, "\"I AM GOING LEGIT!\"";
    RaceStraightSub = 0x7A_3278, "%s ANNOUNCES AT A PRESS EVENT";
    RaceOutItem = 0x7A_32A0, "%s leaves the mayoral race";
    RaceOutHead = 0x7A_32C4, "ONE FEWER CANDIDATE!";
    RaceOutSub = 0x7A_32DC, "%s SAYS THE TIME IS WRONG";
    RaceBackItem = 0x7A_3304, "%s is back in the race";
    RaceBackHead = 0x7A_3320, "NOT SO FAST!";
    RaceBackSub = 0x7A_3328, "%s GOES BACK TO WAR";
    // the call for a vote
    CalledDeadItem = 0x7A_3340, "A mayoral vote was called after the mayor died";
    CalledDeadHead = 0x7A_3374, "VOTE CALLED AFTER MAYOR'S DEATH!";
    CalledDeadSub = 0x7A_3394, "CITY IN TURMOIL AFTER THE MAYOR'S DEATH!";
    CalledTermItem = 0x7A_33B8, "The mayor's term is ending and a vote is due";
    CalledTermHead = 0x7A_33E0, "TIME TO VOTE!";
    CalledTermSub = 0x7A_33F4, "THE CAMPAIGN GETS UNDER WAY!";
    // F.B.I. crackdown, Lucky, milestones
    CrackdownItem = 0x7A_3410, "Federal agents removed police officers";
    CrackdownHead = 0x7A_3434, "POLICE FORCE ROCKED!";
    CrackdownSub = 0x7A_3448, "FEDERAL AGENTS REPORT \"CORRUPTION IN THE FORCE\"!";
    LuckyHead = 0x7A_347C, "HITMAN HIRED!";
    LuckySub = 0x7A_3490, "%s SIGNS A TOP HITMAN";
    InfluenceHead = 0x7A_34B4, "BOSS GAINS GROUND!";
    InfluenceSub = 0x7A_34CC, "CITY HALL SAYS \"%s HOLDS %i%% OF THE CITY\"";
    MoneyLowHead = 0x7A_34FC, "MONEY ROLLS IN!";
    MoneyLowSub = 0x7A_350C, "FEDERAL AGENTS SAY \"%s HAS HIDDEN %s\"!";
    MoneyMidHead = 0x7A_3538, "SEVEN FIGURES!";
    MoneyMidSub = 0x7A_354C, "FEDERAL AGENTS SAY \"%s HAS MADE %s\"!";
    MoneyHighHead = 0x7A_357C, "EVEN MORE MONEY!";
    MoneyHighSub = 0x7A_3590, "FEDERAL AGENTS SAY \"%s HAS MADE OVER %s\"";
    IncomeHead = 0x7A_35BC, "IS CRIME PAYING?";
    IncomeSub = 0x7A_35D0, "FEDERAL AGENTS SAY %s \"MAKES OVER %s A WEEK\"";
    ArmyHead = 0x7A_3604, "A GANG ARMY GROWS!";
    ArmySub = 0x7A_361C, "%s HIRES %i HOODS TO HOLD POWER!";
    SuccessionHead = 0x7A_3648, "WARLORD FALLS!";
    SuccessionSub = 0x7A_365C, "%s TAKES OVER THE OLD EMPIRE!";
    BankruptHead = 0x7A_3688, "BANKRUPT!";
    BankruptSub = 0x7A_3690, "%s GOES BANKRUPT!";
    VictimsHead = 0x7A_36A8, "A BLOODY WEEK!";
    VictimsSub = 0x7A_36BC, "THE LATEST COUNT OF DEAD IN THE GANG WAR";
    // the default headlines: week 0, then the eight of the draw
    Default0Head = 0x7A_36E4, "RIVAL GANGS MOVE INTO TOWN!";
    Default0Sub = 0x7A_3700, "CITY HALL SHAKEN BY BRIBERY SCANDAL AS DRY LAWS BEGIN";
    Default1Head = 0x7A_3738, "GANG WAR LOOMS!";
    Default1Sub = 0x7A_3754, "OFFICIALS WARN OF TROUBLE AHEAD";
    Default2Head = 0x7A_3780, "CRIME SPREADS NATIONWIDE!";
    Default2Sub = 0x7A_379C, "ORGANISED GANGS ACTIVE IN EVERY STATE!";
    Default3Head = 0x7A_37C8, "WOMEN RALLY FOR THE DRY LAWS!";
    Default3Sub = 0x7A_37E4, "CAMPAIGNERS PRESS FOR STRICTER LAWS!";
    Default4Head = 0x7A_3818, "DRY STATES WARNED!";
    Default4Sub = 0x7A_3834, "CAPITAL CAUTIONS ABOUT RISING CRIME";
    Default5Head = 0x7A_385C, "VIOLENCE SPREADS!";
    Default5Sub = 0x7A_3878, "NO TOWN ESCAPES THE BOOTLEG TRADE";
    Default6Head = 0x7A_38B8, "SOBER WORKERS PRODUCE MORE";
    Default6Sub = 0x7A_38D0, "FACTORY OWNERS WANT HARSHER ENFORCEMENT";
    Default7Head = 0x7A_38FC, "BAD LIQUOR KILLS!";
    Default7Sub = 0x7A_390C, "TAX AGENTS WARN ABOUT BOOTLEG DRINK";
    Default8Head = 0x7A_3948, "CRIME RATE DOUBLES!";
    Default8Sub = 0x7A_3968, "BOOTLEG TRADE BRINGS TWICE THE GANGSTERS TO EVERY TOWN!";
    // the paper's name, by the office nearest to the player's headquarters
    Paper0 = 0x7A_39A4, "The Daily Post";
    Paper1 = 0x7A_39B8, "The Daily Times";
    Paper2 = 0x7A_39D0, "The Daily Herald";
    Paper3 = 0x7A_39E8, "The Daily Tribune";
    // the location text's formats (named places are arguments)
    LocJunctionRail = 0x7B_2974, "%s meets %s at the %s railway";
    LocBetweenRail = 0x7B_29A0, "%s, from %s to %s, by the %s railway";
    LocRailThrough = 0x7B_29CC, "%s railway running through %s";
    LocRailBetween = 0x7B_29E8, "%s railway, from %s to %s";
    LocOnBy = 0x7B_2A08, "%s at %s";
    LocOnBetween = 0x7B_2A14, "%s from %s to %s";
    LocJunction = 0x7B_2A2C, "%s meets %s";
    LocOnAmpRiver = 0x7B_2A68, "%s and %s beside the %s river";
    LocBetweenRiver = 0x7B_2A84, "%s from %s to %s beside the %s river";
    LocRiverCrossing = 0x7B_2AAC, "%s river crossing at %s";
    LocRiverBetween2 = 0x7B_2AC8, "%s river from %s to %s";
    LocCornerRiver = 0x7B_2B68, "%s and %s corner beside the %s river";
    LocRiverBetween4 = 0x7B_2C34, "%s river inside %s, %s, %s and %s";
    LocRailBridgeBy = 0x7B_2F38, "%s railway bridge near %s";
    LocRailBridge = 0x7B_2F54, "%s railway bridge";
    LocBridgeBy = 0x7B_2F6C, "%s bridge near %s";
    LocBridge = 0x7B_2F80, "%s bridge";
    LocPark = 0x7B_2F90, "%s park inside %s, %s, %s and %s";
    LocCenter = 0x7B_2FD8, "middle of %s, %s, %s and %s";
    LocOnCorner = 0x7B_3028, "corner of %s and %s";
    // the building window's lines (the label is followed by five \x01 spacers, as the window draws it)
    WinControlYou = 0x7B_C9A8, "You run this place.\n\n";
    WinControlOther = 0x7B_C9CC, "%s runs this place.\n\n";
    WinPayYou = 0x7B_CA8C, "\n%s pays you $%i a week.\n";
    WinPayArrears = 0x7B_CA5C, "\n%s pays you $%i a week, owing $%i.\n";
    WinPayOther = 0x7B_CAAC, "\n%s pays %s $%i a week.\n";
    WinPaying = 0x7B_CBBC, "You pay %s ";
    WinWeek = 0x7B_CBD4, " per week.";
    WinProfit = 0x7B_BEAC, "Gain:\x01\x01\x01\x01\x01%s\n";
    WinBrokeEven = 0x7B_BEBC, "Gain:\x01\x01\x01\x01\x01Nil\n";
    WinLoss = 0x7B_BED4, "Deficit:\x01\x01\x01\x01\x01%s\n";
    WinValue = 0x7B_BEE4, "Worth:\x01\x01\x01\x01\x01%s\n";
    WinSecurity = 0x7B_BEFC, "Guards:\x01\x01\x01\x01\x01%s\n";
    WinSecNone = 0x7B_BEF4, "Nil";
    WinSecLow = 0x7B_BF10, "Light";
    WinSecMedium = 0x7B_BF28, "Average";
    WinSecHigh = 0x7B_BF44, "Strong";
    WinSecVeryHigh = 0x7B_BF60, "Extreme";
    WinStatusSetup = 0x7B_BF84, "State:\x01\x01\x01\x01\x01Starting\n";
    WinStatusTrading = 0x7B_BF9C, "State:\x01\x01\x01\x01\x01Open\n";
    WinStatusClosed = 0x7B_BFB4, "State:\x01\x01\x01\x01\x01Shut\n";
    WinMarketSlumped = 0x7B_BFC8, "Demand:\x01\x01\x01\x01\x01Collapsed\n";
    WinMarketPoor = 0x7B_BFE0, "Demand:\x01\x01\x01\x01\x01Weak\n";
    WinMarketStable = 0x7B_BFF4, "Demand:\x01\x01\x01\x01\x01Steady\n";
    WinMarketGood = 0x7B_C008, "Demand:\x01\x01\x01\x01\x01Strong\n";
    WinMarketBooming = 0x7B_C01C, "Demand:\x01\x01\x01\x01\x01Soaring\n";
    WinCost = 0x7B_C51C, "Price:\x01\x01\x01\x01\x01%s\n";
    WinTime = 0x7B_C52C, "Wait:\x01\x01\x01\x01\x01%i wks\n";
    WinFloat = 0x7B_C584, "Cash:\x01\x01\x01\x01\x01%s\n";
    WinProduced = 0x7B_C71C, "Made:\x01\x01\x01\x01\x01%i\n";
    WinDispatched = 0x7B_C730, "Shipped:\x01\x01\x01\x01\x01%i\n";
    WinWarehouseBoss = 0x7B_C27C, "Nothing but a warehouse.\n";
    WinCrates = 0x7B_CB64, "\nStock:\x01\x01\x01%s\x01\x01\x01%s\x01\x01\x01%s";
    WinSpace = 0x7B_CB7C, "\nRoom: \x01\x01\x01%s\x01\x01\x01%s\x01\x01\x01%s";
    WinGoodsValue = 0x7B_CBA0, "\nWorth: \x01\x01\x01%s\x01\x01\x01%s\x01\x01\x01%s";
    WinEmpty = 0x7B_BD1C, "Nothing here yet.";
    WinAppearsTo = 0x7B_BD50, "The business looks ";
    WinAppearsPoor = 0x7B_BD68, "weak.";
    WinAppearsReasonable = 0x7B_BD70, "fair.";
    WinAppearsGood = 0x7B_BD7C, "strong.";
    WinAppearsExcellent = 0x7B_BD84, "superb.";
    WinSack = 0x7B_BCA4, "Really sack ";
    WinSellFor = 0x7B_BCF4, "Really sell for ";
    // the message log's four list titles
    TitleCombat = 0x79_B650, "Fights";
    TitleGangsters = 0x79_B670, "Gang and Law";
    TitleFailed = 0x79_B6A0, "Refused Orders";
    TitleWaiting = 0x79_B6C0, "Queue";
    // the City Plan's pick prompts
    SelectLocation = 0x7A_4058, "Pick a place";
    SelectPerson = 0x7A_4078, "Pick a person";
    SelectTerritory = 0x7A_4014, "Pick an area";
    // the location text's fixed names: the river, the railroad and the four parks
    River = 0x7B_2960, "RIVER";
    Railroad = 0x7B_296C, "RAILROAD";
    ParkNw = 0x7B_2938, "NORTHWEST";
    ParkNe = 0x7B_2940, "NORTHEAST";
    ParkSw = 0x7B_294C, "SOUTHWEST";
    ParkSe = 0x7B_2958, "SOUTHEAST";
}

/// The directives of a format (`s`, `i`, `d`, `%`) in order: two strings agree when these sequences are equal.
pub fn directives(s: &str) -> Vec<char> {
    let mut out = Vec::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '%' {
            if let Some(d) = it.next() {
                out.push(d);
            }
        }
    }
    out
}

/// `sprintf` for the paper's formats: `%s` / `%i` / `%d` take the next argument (an empty one when there are fewer
/// arguments than directives), `%%` is a percent sign.
pub fn format_with(f: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(f.len() + 16);
    let mut it = f.chars();
    let mut next = 0;
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('%') => out.push('%'),
            Some('s' | 'i' | 'd') => {
                out.push_str(args.get(next).copied().unwrap_or(""));
                next += 1;
            }
            Some(o) => {
                out.push('%');
                out.push(o);
            }
            None => out.push('%'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::exe::ExeTexts;

    #[test]
    fn format_with_fills_directives() {
        assert_eq!(format_with("%s and %s", &["a", "b"]), "a and b");
        assert_eq!(format_with("%s has %i%% of %s", &["a", "7", "b"]), "a has 7% of b");
        assert_eq!(format_with("%s and %s", &["a"]), "a and ");
        assert_eq!(format_with("plain", &["x"]), "plain");
        assert_eq!(directives("%s a %i b %% c %d"), vec!['s', 'i', '%', 'd']);
    }

    #[test]
    fn fallbacks_use_known_directives_only() {
        for (k, (va, fb)) in NEWS_TABLE.iter().enumerate() {
            assert!(directives(fb).iter().all(|d| matches!(d, 's' | 'i' | 'd' | '%')), "fallback {k}");
            assert!(*va >= 0x79_A000, "address {k}");
        }
    }

    /// With the install, every string is read (a fallback is never what the table holds): each address names a
    /// string whose directives match its fallback's, and the text differs from the fallback.
    #[test]
    fn install_gives_every_string() {
        let Some(g) = crate::test_game_dir() else { return };
        let t = ExeTexts::load(&g);
        let d = ExeTexts::default();
        for (k, (_, fb)) in NEWS_TABLE.iter().enumerate() {
            let id: News = unsafe { std::mem::transmute(k as u8) };
            assert_ne!(t.news(id), *fb, "entry {k} fell back");
            assert_eq!(directives(t.news(id)), directives(fb), "entry {k}");
            assert_eq!(d.news(id), *fb);
        }
    }
}
