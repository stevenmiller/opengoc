// SPDX-License-Identifier: GPL-3.0-or-later
//! Orders (docs/systems/orders.md): the order types (= the 61 records of `crime.txt`), the order object (the
//! 0x70-byte "route" of a person: an order head plus the goal steps that carry it out), its flag word and phases,
//! and the weekly rules for a lieutenant's order list. Read from the route loader 0x566C60, the debug panel
//! 0x719F90, the recruit order 0x4CF0A0, the order report 0x6D9CA0 and the lieutenant week 0x48E140.
//!
//! Where orders live (object offsets):
//! - person `+0x54`: the order being carried out (the current order, with its goal steps);
//! - hood `+0x88`: queued orders (route list); the accountant has a second list `+0xFC`;
//! - lieutenant (type 0x1F) `+0x200`: the week's orders ("plans", 0x74-byte objects: an order head at `+4` and
//!   six `u32` at `+0x50..`), `+0x258`: the week copies of the plans (made by 0x48FF60 at the week start, `plans::world::make_week_copies`,
//!   updated by `Lieutenant_order_done`; run 49 d6).

use formats::save::objects::person::{Route, RouteHead};

/// Number of order types (`crime.txt` records, read with a fixed count).
pub const ORDER_TYPES: usize = 61;

/// The order types: index into `crime.txt` (game `+0x16F8 + 0x20 × type`), names from the file's `# type`
/// column. The in-game name is the record's crime string (`0x561450` prints it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum OrderType {
    Goto = 0,
    GuardBusiness,
    OwnBusiness,
    KillType,
    Stand,
    AdjustProtection,
    BuyPremises,
    CollectProtection,
    Donate,
    SetUpBusiness,
    SetUpMeeting,
    RendezvousWithSpy,
    Explore,
    LieLow,
    Patrol,
    Recruit,
    ReturnToBase,
    Bribe,
    Extort,
    Intimidate,
    Kidnap,
    Raid,
    Spy,
    Ambush,
    Assault,
    Bomb,
    Kill,
    SmashUp,
    Torch,
    Tail,
    Wait,
    Export,
    EscortPrisoner,
    Investigate,
    RemoveBody,
    EscortToCourt,
    Audit,
    EvadeTax,
    EmployPolice,
    GoStraight,
    RunForOffice,
    BribeOfficials,
    GoBackToCrime,
    DropOutOfRunning,
    /// 44..=60: running one of the 17 illegal businesses, in the order of the `crime.txt` records 44..60 (antiques,
    /// card game, casino, counterfeit, dice game, distillation, gambling den, grifting, insider dealing, loan shark,
    /// numbers racket, prostitution, prize fights, speak easy, teamsters, laundering, fencing; run 49 d6, read from
    /// the tables). Not the order of `illegal economics.txt` (15 records, card game first, an Office, no antiques /
    /// laundering / fencing), so a business order is not an index into that file.
    AntiquesRacket,
    CardGame,
    Casino,
    Counterfeit,
    DiceGame,
    Distillation,
    GamblingDen,
    Grifting,
    InsiderDealing,
    LoanShark,
    NumbersRacket,
    Prostitution,
    PrizeFights,
    SpeakEasy,
    Teamsters,
    Laundering,
    Fencing,
}

impl OrderType {
    pub const ALL: [OrderType; ORDER_TYPES] = {
        let mut a = [OrderType::Goto; ORDER_TYPES];
        let mut i = 0;
        while i < ORDER_TYPES {
            // SAFETY: OrderType is repr(u8) with the contiguous discriminants 0..61.
            a[i] = unsafe { std::mem::transmute::<u8, OrderType>(i as u8) };
            i += 1;
        }
        a
    };

    pub fn from_u8(v: u8) -> Option<OrderType> {
        Self::ALL.get(usize::from(v)).copied()
    }

    /// The `# type` name of `crime.txt` (the last line has none; "fencing" is used).
    pub fn code_name(self) -> &'static str {
        const N: [&str; ORDER_TYPES] = [
            "gototype", "guardbusiness", "ownbusiness", "killtype", "standtype", "adjustprotection", "buypremesis",
            "collectprotection", "donate", "setupbusiness", "setupmeeting", "rendevouswithspy", "explore", "lielow",
            "patrol", "recruit", "returntobase", "bribe", "extort", "intimidate", "kidnap", "raid", "spy", "ambush",
            "assault", "bomb", "kill", "smashup", "torch", "tail", "waitorder", "export", "escortprisoner",
            "investigate", "removebody", "escorttocourt", "audit", "evadetax", "employpolice", "gostraight",
            "runforoffice", "bribeofficials", "gobacktocrime", "dropoutofrunning", "antiquesracket", "cardgame",
            "casino", "counterfeit", "dicegame", "distillation", "gamblingden", "grifting", "insiderdealing",
            "loanshark", "numbersracket", "prostitution", "prizefights", "speakeasy", "teamsters", "laundering",
            "fencing",
        ];
        N[self as usize]
    }

    /// Orders that work a whole block (the lieutenant week drops their plans when the block grid is empty or
    /// the squad is too small): collect protection, patrol, extort, and recruit / intimidate without a target.
    pub fn is_block_order(self) -> bool {
        matches!(
            self,
            OrderType::CollectProtection
                | OrderType::Patrol
                | OrderType::Extort
                | OrderType::Recruit
                | OrderType::Intimidate
        )
    }

    /// 44..=60: an illegal business run by the hood.
    pub fn illegal_business(self) -> Option<u8> {
        let v = self as u8;
        (v >= OrderType::AntiquesRacket as u8).then(|| v - OrderType::AntiquesRacket as u8)
    }
}

/// The order's flag word (`u16` used of the dword at order `+0x0C`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OrderFlags(pub u16);

impl OrderFlags {
    /// The save stores the word as two bytes whose bits are put back one by one (0x566C60): byte 0 bits 7..0 →
    /// flag bits 4, 0, 1, 2, 5, 3, 6, 7; byte 1 bit 0 → 8, bit 1 → 9, bits 2–6 → 10–14, bit 7 → 15.
    pub fn from_saved(b: [u8; 2]) -> OrderFlags {
        let (b0, b1) = (u16::from(b[0]), u16::from(b[1]));
        let bit = |v: u16, from: u16, to: u16| ((v >> from) & 1) << to;
        let v = bit(b0, 7, 4)
            | bit(b0, 6, 0)
            | bit(b0, 5, 1)
            | bit(b0, 4, 2)
            | bit(b0, 3, 5)
            | bit(b0, 2, 3)
            | bit(b0, 1, 6)
            | bit(b0, 0, 7)
            | bit(b1, 0, 8)
            | bit(b1, 1, 9)
            | ((b1 >> 2) & 0x1F) << 10
            | bit(b1, 7, 15);
        OrderFlags(v)
    }

    /// Bit 0: the order is done. Every order step sets it when the order ends, on success and on failure (e.g.
    /// recruit: with phase 5 when there is no way to the block); the next step of an order with the bit set calls
    /// `Gangster_next_order` (`tick::order_steps4::export_step` and its siblings; run 49 d6, code-read).
    pub fn ended(self) -> bool {
        self.0 & 1 != 0
    }

    /// Bit 5: the order's results go to the weekly report (`0x6D9CA0` → report 0x437DC0 and 0x6DE6D0).
    pub fn reported(self) -> bool {
        self.0 & 0x20 != 0
    }

    /// Bit 8: the order card's Wait option (`+0x2DB8`, `order_issue`): the order's step that would start the work
    /// (recruit / export phase 1 and their siblings) clears it and runs `Gangster_wait_order` 0x4DC130 instead, so
    /// the gangster waits with the order queued (`tick::order_steps4::squad_wait_order`; run 49 d6, code-read).
    pub fn bit8(self) -> bool {
        self.0 & 0x100 != 0
    }

    /// Bits 10–14: the order's phase (recruit order: 0 choose a place, 1 on the way, 2 arrived, 3 at work,
    /// 4 waiting for the timer, 5 failed).
    pub fn phase(self) -> u8 {
        ((self.0 >> 10) & 0x1F) as u8
    }
}

/// An order as stored (the head of a route or plan), with named fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    /// `+0x10`; `None` when the byte is ≥ 61.
    pub kind: Option<OrderType>,
    pub raw_kind: u8,
    /// `+0x0C`.
    pub flags: OrderFlags,
    /// `+0x08`: ticks left at the current place (reset from `crime.txt` "order time").
    pub timer: i16,
    /// `+0x11`: number of men, the leader included: `order_run::start_plans` takes manpower − 1 squad hoods along;
    /// the plan cleanup 0x494D50 (`tick::order_chain::cleanup_rest`) cuts it to the live schedule slots and leaves
    /// out a plan whose `crime.txt` minimum is above them (run 49 d6, code-read).
    pub manpower: u8,
    /// `+0x14`: target tile (x, y).
    pub target: (i16, i16),
    /// `+0x20`: a counter (recruit: people found).
    pub count: i32,
}

impl Order {
    pub fn from_head(h: &RouteHead) -> Order {
        Order {
            kind: OrderType::from_u8(h.f_10),
            raw_kind: h.f_10,
            flags: OrderFlags::from_saved(h.bits_0c),
            timer: h.f_08,
            manpower: h.f_11,
            target: (h.pos_14.x, h.pos_14.y),
            count: h.f_20.0 as i32,
        }
    }

    pub fn from_route(r: &Route) -> Order {
        Self::from_head(&r.head)
    }
}

/// Phase 4 of a block order (recruit, 0x4CF0A0): while `timer ≥ 1` it falls by the game's per-tick amount
/// (byte game `+0x16D8`); at 0 the block is marked done (0x411EC0), the order goes back to phase 0 and the timer is
/// reloaded with the type's `order_time` (as `i16`). Returns (new timer, back to phase 0).
pub fn block_timer_step(timer: i16, per_tick: u8, order_time: i32) -> (i16, bool) {
    if timer < 1 {
        (order_time as i16, true)
    } else {
        (timer.wrapping_sub(i16::from(per_tick)), false)
    }
}

/// The lieutenant week (0x48E140) keeps a plan of a block order only while its block grid has cells left and
/// its manpower `+0x11` is at most the lieutenant's `+0x1A0` squad + 1. Recruit / intimidate plans with a
/// target (`+0x1C`) are always kept; plans whose person `+0x58` has died are dropped before this check.
pub fn plan_kept(kind: OrderType, has_target: bool, grid_cells: u32, manpower: u8, squad: i32) -> bool {
    let block = match kind {
        OrderType::CollectProtection | OrderType::Patrol | OrderType::Extort => true,
        OrderType::Recruit | OrderType::Intimidate => !has_target,
        _ => false,
    };
    !block || (grid_cells != 0 && i32::from(manpower) <= squad + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn types() {
        assert_eq!(OrderType::from_u8(15), Some(OrderType::Recruit));
        assert_eq!(OrderType::from_u8(36), Some(OrderType::Audit));
        assert_eq!(OrderType::from_u8(60), Some(OrderType::Fencing));
        assert_eq!(OrderType::from_u8(61), None);
        assert_eq!(OrderType::Fencing.illegal_business(), Some(16));
        assert_eq!(OrderType::Torch.code_name(), "torch");
    }

    #[test]
    fn flags_bit_order() {
        // byte 0 bit 3 → flag bit 5 (report), bit 6 → flag bit 0
        assert_eq!(OrderFlags::from_saved([0x08, 0]).0, 0x20);
        assert_eq!(OrderFlags::from_saved([0x40, 0]).0, 0x01);
        // phase 5 + bit 15
        let f = OrderFlags::from_saved([0, (5 << 2) | 0x80]);
        assert_eq!((f.phase(), f.0 & 0x8000), (5, 0x8000));
    }

    #[test]
    fn timers_and_plans() {
        assert_eq!(block_timer_step(0, 4, 166), (166, true));
        assert_eq!(block_timer_step(10, 4, 166), (6, false));
        assert!(plan_kept(OrderType::Patrol, false, 3, 4, 3));
        assert!(!plan_kept(OrderType::Patrol, false, 3, 5, 3));
        assert!(!plan_kept(OrderType::Extort, false, 0, 1, 3));
        assert!(plan_kept(OrderType::Recruit, true, 0, 9, 0));
        assert!(plan_kept(OrderType::Bomb, false, 0, 9, 0));
    }
}
