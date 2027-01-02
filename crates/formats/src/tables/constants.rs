// SPDX-License-Identifier: GPL-3.0-or-later
//! `Data\Constants.txt` (loader `0x72AED0`): 138 integers, each stored in its own global.
//! Generated from the emulator log `re/extract/emu_constants.tsv`; field order = read order.

use crate::xtx::TextReader;
use crate::Result;

/// All values of `Constants.txt`, in the order the game reads them. Doc comments: global address and file line.
#[derive(Debug, Clone, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct Constants {
    /// `0x902770` (line 4)
    pub civilians: i32,
    /// `0x9028E4` (line 5)
    pub judges: i32,
    /// `0x902764` (line 6)
    pub attorneys: i32,
    /// `0x902834` (line 7)
    pub start_hoods: i32,
    /// `0x902848` (line 8)
    pub start_explosives: i32,
    /// `0x9026F8` (line 9)
    pub start_businesses: i32,
    /// `0x9028F0` (line 10)
    pub start_vehicles: i32,
    /// `0x90276C` (line 11)
    pub start_money: i32,
    /// `0x902804` (line 13)
    pub police: i32,
    /// `0x902760` (line 14)
    pub fbi_agents: i32,
    /// `0x902864` (line 18)
    pub owner_fear_range: i32,
    /// `0x9028F8` (line 19)
    pub owner_fear_base: i32,
    /// `0x902774` (line 20)
    pub civilian_fear_range: i32,
    /// `0x9028A0` (line 21)
    pub civilian_fear_base: i32,
    /// `0x902858` (line 22)
    pub illegalperson_fear_range: i32,
    /// `0x902720` (line 23)
    pub illegalperson_fear_base: i32,
    /// `0x902778` (line 24)
    pub hood_fear_range: i32,
    /// `0x9026F4` (line 25)
    pub hood_fear_base: i32,
    /// `0x9027F4` (line 26)
    pub police_fear_range: i32,
    /// `0x90281C` (line 27)
    pub police_fear_base: i32,
    /// `0x9027A4` (line 28)
    pub police_chief_fear_range: i32,
    /// `0x902768` (line 29)
    pub police_chief_fear_base: i32,
    /// `0x902AA4` (line 30)
    pub fbi_fear_range: i32,
    /// `0x902748` (line 31)
    pub fbi_fear_base: i32,
    /// `0x902788` (line 32)
    pub fbi_head_fear_range: i32,
    /// `0x9027FC` (line 33)
    pub fbi_head_fear_base: i32,
    /// `0x902744` (line 34)
    pub attorney_fear_range: i32,
    /// `0x9027D4` (line 35)
    pub attorney_fear_base: i32,
    /// `0x902AB4` (line 36)
    pub judge_fear_range: i32,
    /// `0x902ABC` (line 37)
    pub judge_fear_base: i32,
    /// `0x902810` (line 38)
    pub mayor_fear_range: i32,
    /// `0x902740` (line 39)
    pub mayor_fear_base: i32,
    /// `0x9027B8` (line 40)
    pub reporter_fear_range: i32,
    /// `0x902854` (line 41)
    pub reporter_fear_base: i32,
    /// `0x9028CC` (line 42)
    pub religious_leader_fear_range: i32,
    /// `0x90274C` (line 43)
    pub religious_leader_fear_base: i32,
    /// `0x902B48` (line 46)
    pub owner_hostility_range: i32,
    /// `0x9028EC` (line 47)
    pub owner_hostility_base: i32,
    /// `0x9027E0` (line 48)
    pub civilian_hostility_range: i32,
    /// `0x9027C8` (line 49)
    pub civilian_hostility_base: i32,
    /// `0x902850` (line 50)
    pub illegalperson_hostility_range: i32,
    /// `0x9027C4` (line 51)
    pub illegalperson_hostility_base: i32,
    /// `0x902830` (line 52)
    pub hood_hostility_range: i32,
    /// `0x902B44` (line 53)
    pub hood_hostility_base: i32,
    /// `0x902840` (line 54)
    pub police_hostility_range: i32,
    /// `0x902878` (line 55)
    pub police_hostility_base: i32,
    /// `0x9027C0` (line 56)
    pub police_chief_hostility_range: i32,
    /// `0x902734` (line 57)
    pub police_chief_hostility_base: i32,
    /// `0x902718` (line 58)
    pub fbi_hostility_range: i32,
    /// `0x902B4C` (line 59)
    pub fbi_hostility_base: i32,
    /// `0x90289C` (line 60)
    pub fbi_head_hostility_range: i32,
    /// `0x902AC8` (line 61)
    pub fbi_head_hostility_base: i32,
    /// `0x902870` (line 62)
    pub attorney_hostility_range: i32,
    /// `0x90285C` (line 63)
    pub attorney_hostility_base: i32,
    /// `0x9028C0` (line 64)
    pub judge_hostility_range: i32,
    /// `0x902868` (line 65)
    pub judge_hostility_base: i32,
    /// `0x9027A0` (line 66)
    pub mayor_hostility_range: i32,
    /// `0x902844` (line 67)
    pub mayor_hostility_base: i32,
    /// `0x9028B0` (line 68)
    pub reporter_hostility_range: i32,
    /// `0x902794` (line 69)
    pub reporter_hostility_base: i32,
    /// `0x9028E8` (line 70)
    pub religious_leader_hostility_range: i32,
    /// `0x902AAC` (line 71)
    pub religious_leader_hostility_base: i32,
    /// `0x90283C` (line 74)
    pub owner_squeal_range: i32,
    /// `0x90277C` (line 75)
    pub owner_squeal_base: i32,
    /// `0x9028FC` (line 76)
    pub civilian_squeal_range: i32,
    /// `0x902780` (line 77)
    pub civilian_squeal_base: i32,
    /// `0x902884` (line 78)
    pub illegalperson_squeal_range: i32,
    /// `0x9028DC` (line 79)
    pub illegalperson_squeal_base: i32,
    /// `0x90270C` (line 80)
    pub hood_squeal_range: i32,
    /// `0x9028B8` (line 81)
    pub hood_squeal_base: i32,
    /// `0x90272C` (line 82)
    pub police_squeal_range: i32,
    /// `0x9027A8` (line 83)
    pub police_squeal_base: i32,
    /// `0x902708` (line 84)
    pub police_chief_squeal_range: i32,
    /// `0x902820` (line 85)
    pub police_chief_squeal_base: i32,
    /// `0x902A9C` (line 86)
    pub fbi_squeal_range: i32,
    /// `0x902758` (line 87)
    pub fbi_squeal_base: i32,
    /// `0x9028A8` (line 88)
    pub fbi_head_squeal_range: i32,
    /// `0x9027D8` (line 89)
    pub fbi_head_squeal_base: i32,
    /// `0x902B54` (line 90)
    pub attorney_squeal_range: i32,
    /// `0x9027F0` (line 91)
    pub attorney_squeal_base: i32,
    /// `0x9028E0` (line 92)
    pub judge_squeal_range: i32,
    /// `0x90280C` (line 93)
    pub judge_squeal_base: i32,
    /// `0x9028F4` (line 94)
    pub mayor_squeal_range: i32,
    /// `0x902A98` (line 95)
    pub mayor_squeal_base: i32,
    /// `0x902714` (line 96)
    pub reporter_squeal_range: i32,
    /// `0x902800` (line 97)
    pub reporter_squeal_base: i32,
    /// `0x902888` (line 98)
    pub religious_leader_squeal_range: i32,
    /// `0x9027EC` (line 99)
    pub religious_leader_squeal_base: i32,
    /// `0x902784` (line 107)
    pub loyalty_range: i32,
    /// `0x9028BC` (line 108)
    pub loyalty_base: i32,
    /// `0x902B50` (line 112)
    pub owner_case_bribe_base: i32,
    /// `0x902704` (line 113)
    pub owner_case_bribe_multiplier: i32,
    /// `0x9028AC` (line 114)
    pub owner_bribe_base: i32,
    /// `0x90287C` (line 115)
    pub owner_bribe_multiplier: i32,
    /// `0x9027D0` (line 116)
    pub snitch_bribe_base: i32,
    /// `0x90282C` (line 117)
    pub snitch_bribe_multiplier: i32,
    /// `0x902724` (line 118)
    pub attorney_case_bribe_base: i32,
    /// `0x902898` (line 119)
    pub attorney_case_bribe_multiplier: i32,
    /// `0x9027DC` (line 120)
    pub attorney_bribe_base: i32,
    /// `0x9027E8` (line 121)
    pub attorney_bribe_multiplier: i32,
    /// `0x902900` (line 122)
    pub judge_case_bribe_base: i32,
    /// `0x9028A4` (line 123)
    pub judge_case_bribe_multiplier: i32,
    /// `0x9028C4` (line 124)
    pub judge_bribe_base: i32,
    /// `0x902790` (line 125)
    pub judge_bribe_multiplier: i32,
    /// `0x902B3C` (line 126)
    pub mayor_bribe_base: i32,
    /// `0x9028D8` (line 127)
    pub mayor_bribe_multiplier: i32,
    /// `0x902B34` (line 128)
    pub people_case_bribe_base: i32,
    /// `0x9028C8` (line 129)
    pub people_case_bribe_multiplier: i32,
    /// `0x902838` (line 130)
    pub people_bribe_base: i32,
    /// `0x9027B4` (line 131)
    pub people_bribe_multiplier: i32,
    /// `0x902AB8` (line 132)
    pub police_case_bribe_base: i32,
    /// `0x90279C` (line 133)
    pub police_case_bribe_multiplier: i32,
    /// `0x9027B0` (line 134)
    pub police_bribe_base: i32,
    /// `0x9028D4` (line 135)
    pub police_bribe_multiplier: i32,
    /// `0x902AC0` (line 136)
    pub religious_leader_bribe_base: i32,
    /// `0x90275C` (line 137)
    pub religious_leader_bribe_multiplier: i32,
    /// `0x902AA0` (line 138)
    pub reporter_bribe_base: i32,
    /// `0x9027AC` (line 139)
    pub reporter_bribe_multiplier: i32,
    /// `0x9028B4` (line 140)
    pub police_chief_bribe_base: i32,
    /// `0x902904` (line 141)
    pub police_chief_bribe_multiplier: i32,
    /// `0x902894` (line 145)
    pub election_min_blocks: i32,
    /// `0x902814` (line 146)
    pub election_cost_divisor: i32,
    /// `0x902824` (line 150)
    pub court_investigator_squeal_add: i32,
    /// `0x902AB0` (line 151)
    pub court_loyalty_add: i32,
    /// `0x902818` (line 152)
    pub court_case_against_mul: i32,
    /// `0x902B40` (line 153)
    pub court_case_for_mul: i32,
    /// `0x9026FC` (line 157)
    pub split_loyalty_threshold: i32,
    /// `0x90284C` (line 158)
    pub split_hostility_fear_threshold: i32,
    /// `0x902730` (line 162)
    pub order_time_location: i32,
    /// `0x9027BC` (line 163)
    pub order_time_block: i32,
    /// `0x902890` (line 164)
    pub order_time_block_visit_location: i32,
    /// `0x90271C` (line 168)
    pub suspicion_base_illegal_income: i32,
    /// `0x9026F0` (line 169)
    pub suspicion_accountant_divisor: i32,
    /// `0x902750` (line 170)
    pub suspicion_increase_multiplier: i32,
    /// `0x902B38` (line 174)
    pub police_patrol_divisor: i32,
    /// `0x902908` (line 178)
    pub recruit_intelligence_add: i32,
    /// `0x902728` (line 179)
    pub recruit_gang_size_add_average: i32,
    /// `0x902AA8` (line 180)
    pub recruit_gang_size_add_highest: i32,
}

/// Global address of every field, in read order (for cross-referencing the exe).
pub const GLOBALS: [(&str, u32); 138] = [
    ("civilians", 0x902770),
    ("judges", 0x9028E4),
    ("attorneys", 0x902764),
    ("start_hoods", 0x902834),
    ("start_explosives", 0x902848),
    ("start_businesses", 0x9026F8),
    ("start_vehicles", 0x9028F0),
    ("start_money", 0x90276C),
    ("police", 0x902804),
    ("fbi_agents", 0x902760),
    ("owner_fear_range", 0x902864),
    ("owner_fear_base", 0x9028F8),
    ("civilian_fear_range", 0x902774),
    ("civilian_fear_base", 0x9028A0),
    ("illegalperson_fear_range", 0x902858),
    ("illegalperson_fear_base", 0x902720),
    ("hood_fear_range", 0x902778),
    ("hood_fear_base", 0x9026F4),
    ("police_fear_range", 0x9027F4),
    ("police_fear_base", 0x90281C),
    ("police_chief_fear_range", 0x9027A4),
    ("police_chief_fear_base", 0x902768),
    ("fbi_fear_range", 0x902AA4),
    ("fbi_fear_base", 0x902748),
    ("fbi_head_fear_range", 0x902788),
    ("fbi_head_fear_base", 0x9027FC),
    ("attorney_fear_range", 0x902744),
    ("attorney_fear_base", 0x9027D4),
    ("judge_fear_range", 0x902AB4),
    ("judge_fear_base", 0x902ABC),
    ("mayor_fear_range", 0x902810),
    ("mayor_fear_base", 0x902740),
    ("reporter_fear_range", 0x9027B8),
    ("reporter_fear_base", 0x902854),
    ("religious_leader_fear_range", 0x9028CC),
    ("religious_leader_fear_base", 0x90274C),
    ("owner_hostility_range", 0x902B48),
    ("owner_hostility_base", 0x9028EC),
    ("civilian_hostility_range", 0x9027E0),
    ("civilian_hostility_base", 0x9027C8),
    ("illegalperson_hostility_range", 0x902850),
    ("illegalperson_hostility_base", 0x9027C4),
    ("hood_hostility_range", 0x902830),
    ("hood_hostility_base", 0x902B44),
    ("police_hostility_range", 0x902840),
    ("police_hostility_base", 0x902878),
    ("police_chief_hostility_range", 0x9027C0),
    ("police_chief_hostility_base", 0x902734),
    ("fbi_hostility_range", 0x902718),
    ("fbi_hostility_base", 0x902B4C),
    ("fbi_head_hostility_range", 0x90289C),
    ("fbi_head_hostility_base", 0x902AC8),
    ("attorney_hostility_range", 0x902870),
    ("attorney_hostility_base", 0x90285C),
    ("judge_hostility_range", 0x9028C0),
    ("judge_hostility_base", 0x902868),
    ("mayor_hostility_range", 0x9027A0),
    ("mayor_hostility_base", 0x902844),
    ("reporter_hostility_range", 0x9028B0),
    ("reporter_hostility_base", 0x902794),
    ("religious_leader_hostility_range", 0x9028E8),
    ("religious_leader_hostility_base", 0x902AAC),
    ("owner_squeal_range", 0x90283C),
    ("owner_squeal_base", 0x90277C),
    ("civilian_squeal_range", 0x9028FC),
    ("civilian_squeal_base", 0x902780),
    ("illegalperson_squeal_range", 0x902884),
    ("illegalperson_squeal_base", 0x9028DC),
    ("hood_squeal_range", 0x90270C),
    ("hood_squeal_base", 0x9028B8),
    ("police_squeal_range", 0x90272C),
    ("police_squeal_base", 0x9027A8),
    ("police_chief_squeal_range", 0x902708),
    ("police_chief_squeal_base", 0x902820),
    ("fbi_squeal_range", 0x902A9C),
    ("fbi_squeal_base", 0x902758),
    ("fbi_head_squeal_range", 0x9028A8),
    ("fbi_head_squeal_base", 0x9027D8),
    ("attorney_squeal_range", 0x902B54),
    ("attorney_squeal_base", 0x9027F0),
    ("judge_squeal_range", 0x9028E0),
    ("judge_squeal_base", 0x90280C),
    ("mayor_squeal_range", 0x9028F4),
    ("mayor_squeal_base", 0x902A98),
    ("reporter_squeal_range", 0x902714),
    ("reporter_squeal_base", 0x902800),
    ("religious_leader_squeal_range", 0x902888),
    ("religious_leader_squeal_base", 0x9027EC),
    ("loyalty_range", 0x902784),
    ("loyalty_base", 0x9028BC),
    ("owner_case_bribe_base", 0x902B50),
    ("owner_case_bribe_multiplier", 0x902704),
    ("owner_bribe_base", 0x9028AC),
    ("owner_bribe_multiplier", 0x90287C),
    ("snitch_bribe_base", 0x9027D0),
    ("snitch_bribe_multiplier", 0x90282C),
    ("attorney_case_bribe_base", 0x902724),
    ("attorney_case_bribe_multiplier", 0x902898),
    ("attorney_bribe_base", 0x9027DC),
    ("attorney_bribe_multiplier", 0x9027E8),
    ("judge_case_bribe_base", 0x902900),
    ("judge_case_bribe_multiplier", 0x9028A4),
    ("judge_bribe_base", 0x9028C4),
    ("judge_bribe_multiplier", 0x902790),
    ("mayor_bribe_base", 0x902B3C),
    ("mayor_bribe_multiplier", 0x9028D8),
    ("people_case_bribe_base", 0x902B34),
    ("people_case_bribe_multiplier", 0x9028C8),
    ("people_bribe_base", 0x902838),
    ("people_bribe_multiplier", 0x9027B4),
    ("police_case_bribe_base", 0x902AB8),
    ("police_case_bribe_multiplier", 0x90279C),
    ("police_bribe_base", 0x9027B0),
    ("police_bribe_multiplier", 0x9028D4),
    ("religious_leader_bribe_base", 0x902AC0),
    ("religious_leader_bribe_multiplier", 0x90275C),
    ("reporter_bribe_base", 0x902AA0),
    ("reporter_bribe_multiplier", 0x9027AC),
    ("police_chief_bribe_base", 0x9028B4),
    ("police_chief_bribe_multiplier", 0x902904),
    ("election_min_blocks", 0x902894),
    ("election_cost_divisor", 0x902814),
    ("court_investigator_squeal_add", 0x902824),
    ("court_loyalty_add", 0x902AB0),
    ("court_case_against_mul", 0x902818),
    ("court_case_for_mul", 0x902B40),
    ("split_loyalty_threshold", 0x9026FC),
    ("split_hostility_fear_threshold", 0x90284C),
    ("order_time_location", 0x902730),
    ("order_time_block", 0x9027BC),
    ("order_time_block_visit_location", 0x902890),
    ("suspicion_base_illegal_income", 0x90271C),
    ("suspicion_accountant_divisor", 0x9026F0),
    ("suspicion_increase_multiplier", 0x902750),
    ("police_patrol_divisor", 0x902B38),
    ("recruit_intelligence_add", 0x902908),
    ("recruit_gang_size_add_average", 0x902728),
    ("recruit_gang_size_add_highest", 0x902AA8),
];

impl Constants {
    /// Reads the values with `read_int` in the game's order (`0x72AED0`). The game attempts every read and then
    /// stops at startup (caller `0x72BA90`) if any of them failed; this parser stops at the first failure.
    pub fn parse(data: &[u8]) -> Result<Constants> {
        let mut r = TextReader::new(data);
        Ok(Constants {
            civilians: r.int()?,
            judges: r.int()?,
            attorneys: r.int()?,
            start_hoods: r.int()?,
            start_explosives: r.int()?,
            start_businesses: r.int()?,
            start_vehicles: r.int()?,
            start_money: r.int()?,
            police: r.int()?,
            fbi_agents: r.int()?,
            owner_fear_range: r.int()?,
            owner_fear_base: r.int()?,
            civilian_fear_range: r.int()?,
            civilian_fear_base: r.int()?,
            illegalperson_fear_range: r.int()?,
            illegalperson_fear_base: r.int()?,
            hood_fear_range: r.int()?,
            hood_fear_base: r.int()?,
            police_fear_range: r.int()?,
            police_fear_base: r.int()?,
            police_chief_fear_range: r.int()?,
            police_chief_fear_base: r.int()?,
            fbi_fear_range: r.int()?,
            fbi_fear_base: r.int()?,
            fbi_head_fear_range: r.int()?,
            fbi_head_fear_base: r.int()?,
            attorney_fear_range: r.int()?,
            attorney_fear_base: r.int()?,
            judge_fear_range: r.int()?,
            judge_fear_base: r.int()?,
            mayor_fear_range: r.int()?,
            mayor_fear_base: r.int()?,
            reporter_fear_range: r.int()?,
            reporter_fear_base: r.int()?,
            religious_leader_fear_range: r.int()?,
            religious_leader_fear_base: r.int()?,
            owner_hostility_range: r.int()?,
            owner_hostility_base: r.int()?,
            civilian_hostility_range: r.int()?,
            civilian_hostility_base: r.int()?,
            illegalperson_hostility_range: r.int()?,
            illegalperson_hostility_base: r.int()?,
            hood_hostility_range: r.int()?,
            hood_hostility_base: r.int()?,
            police_hostility_range: r.int()?,
            police_hostility_base: r.int()?,
            police_chief_hostility_range: r.int()?,
            police_chief_hostility_base: r.int()?,
            fbi_hostility_range: r.int()?,
            fbi_hostility_base: r.int()?,
            fbi_head_hostility_range: r.int()?,
            fbi_head_hostility_base: r.int()?,
            attorney_hostility_range: r.int()?,
            attorney_hostility_base: r.int()?,
            judge_hostility_range: r.int()?,
            judge_hostility_base: r.int()?,
            mayor_hostility_range: r.int()?,
            mayor_hostility_base: r.int()?,
            reporter_hostility_range: r.int()?,
            reporter_hostility_base: r.int()?,
            religious_leader_hostility_range: r.int()?,
            religious_leader_hostility_base: r.int()?,
            owner_squeal_range: r.int()?,
            owner_squeal_base: r.int()?,
            civilian_squeal_range: r.int()?,
            civilian_squeal_base: r.int()?,
            illegalperson_squeal_range: r.int()?,
            illegalperson_squeal_base: r.int()?,
            hood_squeal_range: r.int()?,
            hood_squeal_base: r.int()?,
            police_squeal_range: r.int()?,
            police_squeal_base: r.int()?,
            police_chief_squeal_range: r.int()?,
            police_chief_squeal_base: r.int()?,
            fbi_squeal_range: r.int()?,
            fbi_squeal_base: r.int()?,
            fbi_head_squeal_range: r.int()?,
            fbi_head_squeal_base: r.int()?,
            attorney_squeal_range: r.int()?,
            attorney_squeal_base: r.int()?,
            judge_squeal_range: r.int()?,
            judge_squeal_base: r.int()?,
            mayor_squeal_range: r.int()?,
            mayor_squeal_base: r.int()?,
            reporter_squeal_range: r.int()?,
            reporter_squeal_base: r.int()?,
            religious_leader_squeal_range: r.int()?,
            religious_leader_squeal_base: r.int()?,
            loyalty_range: r.int()?,
            loyalty_base: r.int()?,
            owner_case_bribe_base: r.int()?,
            owner_case_bribe_multiplier: r.int()?,
            owner_bribe_base: r.int()?,
            owner_bribe_multiplier: r.int()?,
            snitch_bribe_base: r.int()?,
            snitch_bribe_multiplier: r.int()?,
            attorney_case_bribe_base: r.int()?,
            attorney_case_bribe_multiplier: r.int()?,
            attorney_bribe_base: r.int()?,
            attorney_bribe_multiplier: r.int()?,
            judge_case_bribe_base: r.int()?,
            judge_case_bribe_multiplier: r.int()?,
            judge_bribe_base: r.int()?,
            judge_bribe_multiplier: r.int()?,
            mayor_bribe_base: r.int()?,
            mayor_bribe_multiplier: r.int()?,
            people_case_bribe_base: r.int()?,
            people_case_bribe_multiplier: r.int()?,
            people_bribe_base: r.int()?,
            people_bribe_multiplier: r.int()?,
            police_case_bribe_base: r.int()?,
            police_case_bribe_multiplier: r.int()?,
            police_bribe_base: r.int()?,
            police_bribe_multiplier: r.int()?,
            religious_leader_bribe_base: r.int()?,
            religious_leader_bribe_multiplier: r.int()?,
            reporter_bribe_base: r.int()?,
            reporter_bribe_multiplier: r.int()?,
            police_chief_bribe_base: r.int()?,
            police_chief_bribe_multiplier: r.int()?,
            election_min_blocks: r.int()?,
            election_cost_divisor: r.int()?,
            court_investigator_squeal_add: r.int()?,
            court_loyalty_add: r.int()?,
            court_case_against_mul: r.int()?,
            court_case_for_mul: r.int()?,
            split_loyalty_threshold: r.int()?,
            split_hostility_fear_threshold: r.int()?,
            order_time_location: r.int()?,
            order_time_block: r.int()?,
            order_time_block_visit_location: r.int()?,
            suspicion_base_illegal_income: r.int()?,
            suspicion_accountant_divisor: r.int()?,
            suspicion_increase_multiplier: r.int()?,
            police_patrol_divisor: r.int()?,
            recruit_intelligence_add: r.int()?,
            recruit_gang_size_add_average: r.int()?,
            recruit_gang_size_add_highest: r.int()?,
        })
    }

    /// The values as a list in read order (same order as [`GLOBALS`]).
    pub fn values(&self) -> Vec<i32> {
        vec![
            self.civilians,
            self.judges,
            self.attorneys,
            self.start_hoods,
            self.start_explosives,
            self.start_businesses,
            self.start_vehicles,
            self.start_money,
            self.police,
            self.fbi_agents,
            self.owner_fear_range,
            self.owner_fear_base,
            self.civilian_fear_range,
            self.civilian_fear_base,
            self.illegalperson_fear_range,
            self.illegalperson_fear_base,
            self.hood_fear_range,
            self.hood_fear_base,
            self.police_fear_range,
            self.police_fear_base,
            self.police_chief_fear_range,
            self.police_chief_fear_base,
            self.fbi_fear_range,
            self.fbi_fear_base,
            self.fbi_head_fear_range,
            self.fbi_head_fear_base,
            self.attorney_fear_range,
            self.attorney_fear_base,
            self.judge_fear_range,
            self.judge_fear_base,
            self.mayor_fear_range,
            self.mayor_fear_base,
            self.reporter_fear_range,
            self.reporter_fear_base,
            self.religious_leader_fear_range,
            self.religious_leader_fear_base,
            self.owner_hostility_range,
            self.owner_hostility_base,
            self.civilian_hostility_range,
            self.civilian_hostility_base,
            self.illegalperson_hostility_range,
            self.illegalperson_hostility_base,
            self.hood_hostility_range,
            self.hood_hostility_base,
            self.police_hostility_range,
            self.police_hostility_base,
            self.police_chief_hostility_range,
            self.police_chief_hostility_base,
            self.fbi_hostility_range,
            self.fbi_hostility_base,
            self.fbi_head_hostility_range,
            self.fbi_head_hostility_base,
            self.attorney_hostility_range,
            self.attorney_hostility_base,
            self.judge_hostility_range,
            self.judge_hostility_base,
            self.mayor_hostility_range,
            self.mayor_hostility_base,
            self.reporter_hostility_range,
            self.reporter_hostility_base,
            self.religious_leader_hostility_range,
            self.religious_leader_hostility_base,
            self.owner_squeal_range,
            self.owner_squeal_base,
            self.civilian_squeal_range,
            self.civilian_squeal_base,
            self.illegalperson_squeal_range,
            self.illegalperson_squeal_base,
            self.hood_squeal_range,
            self.hood_squeal_base,
            self.police_squeal_range,
            self.police_squeal_base,
            self.police_chief_squeal_range,
            self.police_chief_squeal_base,
            self.fbi_squeal_range,
            self.fbi_squeal_base,
            self.fbi_head_squeal_range,
            self.fbi_head_squeal_base,
            self.attorney_squeal_range,
            self.attorney_squeal_base,
            self.judge_squeal_range,
            self.judge_squeal_base,
            self.mayor_squeal_range,
            self.mayor_squeal_base,
            self.reporter_squeal_range,
            self.reporter_squeal_base,
            self.religious_leader_squeal_range,
            self.religious_leader_squeal_base,
            self.loyalty_range,
            self.loyalty_base,
            self.owner_case_bribe_base,
            self.owner_case_bribe_multiplier,
            self.owner_bribe_base,
            self.owner_bribe_multiplier,
            self.snitch_bribe_base,
            self.snitch_bribe_multiplier,
            self.attorney_case_bribe_base,
            self.attorney_case_bribe_multiplier,
            self.attorney_bribe_base,
            self.attorney_bribe_multiplier,
            self.judge_case_bribe_base,
            self.judge_case_bribe_multiplier,
            self.judge_bribe_base,
            self.judge_bribe_multiplier,
            self.mayor_bribe_base,
            self.mayor_bribe_multiplier,
            self.people_case_bribe_base,
            self.people_case_bribe_multiplier,
            self.people_bribe_base,
            self.people_bribe_multiplier,
            self.police_case_bribe_base,
            self.police_case_bribe_multiplier,
            self.police_bribe_base,
            self.police_bribe_multiplier,
            self.religious_leader_bribe_base,
            self.religious_leader_bribe_multiplier,
            self.reporter_bribe_base,
            self.reporter_bribe_multiplier,
            self.police_chief_bribe_base,
            self.police_chief_bribe_multiplier,
            self.election_min_blocks,
            self.election_cost_divisor,
            self.court_investigator_squeal_add,
            self.court_loyalty_add,
            self.court_case_against_mul,
            self.court_case_for_mul,
            self.split_loyalty_threshold,
            self.split_hostility_fear_threshold,
            self.order_time_location,
            self.order_time_block,
            self.order_time_block_visit_location,
            self.suspicion_base_illegal_income,
            self.suspicion_accountant_divisor,
            self.suspicion_increase_multiplier,
            self.police_patrol_divisor,
            self.recruit_intelligence_add,
            self.recruit_gang_size_add_average,
            self.recruit_gang_size_add_highest,
        ]
    }
}

/// The smallest supported city in blocks (the original size); the pack's count limits are set for it, because a
/// larger city scales the counts up together with its size.
pub const PACK_CITY_BLOCKS: i32 = 40 * 32;

impl Constants {
    /// The limit of one pack-supplied number, by field name (the names of [`GLOBALS`]): `(min, max)`. These are the
    /// pack's own limits for an invented table, judgment-free: ranges and divisors at least 1, counts that the
    /// weekly rules and the new-city builder need (a jury of 12 civilians, a judge and an attorney), counts that fit
    /// the smallest supported city, attitude rolls within byte bounds (except signed civilian fear), prices that
    /// cannot overflow the 32-bit price arithmetic. No limit says what a good value is.
    pub fn pack_limit(name: &str) -> (i32, i32) {
        const MONEY: i32 = 1_000_000;
        match name {
            // a jury needs 12 civilians; the cap is 8 per block of the smallest city
            "civilians" => (12, 8 * PACK_CITY_BLOCKS),
            "judges" | "attorneys" => (1, 32),
            "police" => (1, PACK_CITY_BLOCKS / 2),
            "fbi_agents" => (0, 255),
            // the menu clamps the starting hoods to 2..=50 and the businesses to 1..=50
            "start_hoods" => (2, 50),
            "start_businesses" => (1, 50),
            "start_explosives" => (0, 255),
            "start_vehicles" => (0, 64),
            "start_money" => (0, 10 * MONEY),
            "election_min_blocks" => (1, PACK_CITY_BLOCKS),
            "election_cost_divisor" | "police_patrol_divisor" | "suspicion_accountant_divisor" => (1, MONEY),
            "order_time_location" | "order_time_block" | "order_time_block_visit_location" => (1, 12000),
            "split_loyalty_threshold" | "split_hostility_fear_threshold" => (0, 255),
            "recruit_intelligence_add" | "recruit_gang_size_add_average" | "recruit_gang_size_add_highest" => (0, 255),
            "court_investigator_squeal_add" | "court_loyalty_add" => (0, 255),
            n if n.ends_with("_range") => (1, 256),
            // the other `_base` fields are the attitude and loyalty bases (the bribe bases end in `_bribe_base`)
            n if n.ends_with("_bribe_base") => (0, MONEY),
            // Civilian_init (0x5D1FB0) adds this roll to hostility and clamps the sum.
            "civilian_fear_base" => (-255, 255),
            n if n.ends_with("_base") => (0, 255),
            n if n.contains("bribe") && n.ends_with("_multiplier") => (0, 100_000),
            // the remaining numbers (court multipliers, suspicion rates): no reader in this port, a generic limit
            _ => (0, 100_000),
        }
    }

    /// Strict parse of a pack-supplied `CONSTANTS`: exactly 138 numbers in the order of [`GLOBALS`], nothing after
    /// the last, each inside [`Constants::pack_limit`] (no wrapping), and for every attitude pair (`<type>_range`
    /// with `<type>_base`, and loyalty) `base + range` at most 256. Only the civilian fear increment
    /// can be negative. Errors name the field and its limits.
    pub fn parse_pack(data: &[u8]) -> Result<Constants> {
        let mut r = TextReader::new(data);
        let mut vals = Vec::with_capacity(GLOBALS.len());
        for (name, _) in GLOBALS.iter() {
            let v = r.int()?;
            let (lo, hi) = Self::pack_limit(name);
            if !(lo..=hi).contains(&v) {
                return Err(crate::Error::Invalid(format!("constants: {name} is {v}, expected {lo} to {hi}")));
            }
            vals.push(v);
        }
        if !r.only_blanks_left() {
            return Err(crate::Error::Invalid("constants has data after its 138th number".into()));
        }
        let at = |n: &str| GLOBALS.iter().position(|(g, _)| *g == n).map(|i| vals[i]);
        for (name, _) in GLOBALS.iter().filter(|(n, _)| n.ends_with("_range")) {
            let stem = &name[..name.len() - "_range".len()];
            if let (Some(range), Some(base)) = (at(name), at(&format!("{stem}_base"))) {
                if base + range > 256 {
                    return Err(crate::Error::Invalid(format!("constants: {stem} base {base} plus range {range} is above 256 (the stored byte would wrap)")));
                }
            }
        }
        Constants::parse(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pack text of 138 numbers: `f(name)` for each field, one per line with its name as a comment.
    fn pack_text(f: &dyn Fn(&str) -> i32) -> String {
        GLOBALS.iter().map(|(n, _)| format!("# {n}\n{}\n", f(n))).collect()
    }

    /// A valid value for every field: the middle of its attitude pair, the lower limit elsewhere plus one step.
    fn valid(n: &str) -> i32 {
        let (lo, hi) = Constants::pack_limit(n);
        if n.ends_with("_range") { 32.min(hi) } else if n.ends_with("_base") && hi == 255 { 64 } else { lo.max(1).min(hi) }
    }

    #[test]
    fn pack_constants_accept_a_valid_table_and_reject_each_fault() {
        let good = pack_text(&valid);
        let c = Constants::parse_pack(good.as_bytes()).unwrap();
        assert_eq!((c.values().len(), c.civilians, c.owner_fear_range, c.owner_fear_base), (138, 12, 32, 64));
        assert_eq!(Constants::parse(good.as_bytes()).unwrap(), c);
        let err = |s: &str| Constants::parse_pack(s.as_bytes()).unwrap_err().to_string();
        let with = |name: &'static str, v: i32| pack_text(&move |n| if n == name { v } else { valid(n) });
        // ranges and divisors are at least 1
        assert!(err(&with("hood_fear_range", 0)).contains("hood_fear_range is 0, expected 1 to 256"));
        assert!(err(&with("loyalty_range", 0)).contains("loyalty_range is 0"));
        for d in ["election_cost_divisor", "police_patrol_divisor", "suspicion_accountant_divisor"] {
            assert!(err(&with(d, 0)).contains(&format!("{d} is 0, expected 1 to")), "{d}");
        }
        // counts: a jury, a judge and an attorney, and the city's size
        assert!(err(&with("civilians", 11)).contains("civilians is 11, expected 12 to 10240"));
        assert!(err(&with("civilians", 10241)).contains("civilians is 10241"));
        assert!(err(&with("judges", 0)).contains("judges is 0"));
        assert!(err(&with("attorneys", 33)).contains("attorneys is 33"));
        assert!(err(&with("police", 641)).contains("police is 641, expected 1 to 640"));
        assert!(err(&with("start_hoods", 1)).contains("start_hoods is 1, expected 2 to 50"));
        // Only civilian fear can start below zero.
        assert_eq!(Constants::parse_pack(with("civilian_fear_base", -255).as_bytes()).unwrap().civilian_fear_base, -255);
        assert!(err(&with("civilian_fear_base", -256)).contains("civilian_fear_base is -256"));
        assert!(err(&with("owner_fear_base", -1)).contains("owner_fear_base is -1"));
        assert!(err(&with("people_bribe_base", -5)).contains("people_bribe_base is -5"));
        assert!(err(&with("police_chief_bribe_multiplier", 100_001)).contains("police_chief_bribe_multiplier is 100001"));
        assert!(err(&with("start_money", i32::MAX)).contains("start_money"));
        // an attitude pair must fit its byte
        let pair = pack_text(&|n| match n {
            "judge_hostility_base" => 200,
            "judge_hostility_range" => 57,
            _ => valid(n),
        });
        assert!(err(&pair).contains("judge_hostility base 200 plus range 57 is above 256"));
        assert!(Constants::parse_pack(pack_text(&|n| match n { "judge_hostility_base" => 200, "judge_hostility_range" => 56, _ => valid(n) }).as_bytes()).is_ok());
        // exactly 138 numbers
        assert!(err(&good.lines().take(2 * 137).collect::<Vec<_>>().join("\n")).contains("expected a number"));
        assert!(err(&(good.clone() + "1\n")).contains("after its 138th number"));
        assert!(err("").contains("expected a number"));
    }

    #[test]
    fn every_field_has_a_limit_and_the_pairs_exist() {
        for (n, _) in GLOBALS.iter() {
            let (lo, hi) = Constants::pack_limit(n);
            assert!(lo <= hi && (lo >= 0 || *n == "civilian_fear_base"), "{n}");
            if let Some(stem) = n.strip_suffix("_range") {
                assert!(GLOBALS.iter().any(|(g, _)| *g == format!("{stem}_base")), "{n} has no base");
            }
        }
    }

    #[test]
    fn constants() {
        let Some(g) = crate::test_game_dir() else { return };
        let c = Constants::parse(&super::super::load(&g, super::super::files::CONSTANTS).unwrap()).unwrap();
        // values and destinations from the emulator log re/extract/emu_constants.tsv
        assert_eq!((c.civilians, c.judges, c.start_money, c.owner_fear_base), (2000, 12, 6000, -20));
        assert_eq!(c.recruit_gang_size_add_highest, 45);
        assert_eq!(GLOBALS[0], ("civilians", 0x902770));
        assert_eq!(c.values().len(), 138);
    }
}
