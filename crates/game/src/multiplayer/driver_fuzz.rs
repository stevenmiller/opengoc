// SPDX-License-Identifier: GPL-3.0-or-later
//! Random commands against two copies of the same game. Both must refuse or accept exactly
//! the same commands, never panic, and stay identical; only a seat's own living lieutenants
//! may change anything.
use super::*;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn pair() -> Option<(Driver, Driver)> {
    let dir = crate::pack_table_tests::generated_pack("lan-driver-fuzz")?;
    let g = formats::GameDir::new(&dir)
        .with_pack(&dir, false)
        .with_independent(vec![]);
    let new = |seat| {
        Driver::new(
            Session::shared_city(&g).unwrap(),
            seat,
            Roster::default(),
            [0; 32],
        )
        .unwrap()
    };
    let pair = (new(0), new(1));
    std::fs::remove_dir_all(dir).unwrap();
    Some(pair)
}

#[test]
fn random_commands_are_judged_the_same_on_both_sides() {
    use commands::{Card, Org, Res};
    use sim::order_issue;
    use sim::world::ObjId;
    let Some((mut a, mut b)) = pair() else {
        return;
    };
    let start = a.digest();
    a.compare(0, &start).unwrap();
    b.compare(0, &start).unwrap();
    let mut r = Rng(0x5EA7_5EA7);
    let lieutenants = |d: &Driver, g: usize| overlays::lieutenants(&d.s.world, g);
    let mut accepted = 0;
    for step in 0..400 {
        let from = [0, 1, 0, 1, 0, 1, 2, 255][r.below(8)];
        let seat = from.min(1);
        // Mostly the seat's own lieutenants, sometimes another gang's or no one's.
        let pool: Vec<ObjId> = (0..4).flat_map(|g| lieutenants(&a, g)).collect();
        let own = lieutenants(&a, a.roster.gangs[seat as usize] as usize);
        let lt = match r.below(6) {
            0 => pool[r.below(pool.len())],
            1 => ObjId(r.next() as u32),
            2 => a.s.world.gangs[seat as usize].boss,
            _ => own[r.below(own.len())],
        };
        let boss = a.s.world.gangs[usize::from(a.roster.gangs[seat as usize])].boss;
        let edit = match r.below(6) {
            0 => {
                let blocks = order_issue::candidates(&a.s.world, boss, 12, 24);
                let target = match blocks.get(r.below(blocks.len() + 1)) {
                    Some(&t) if r.below(3) != 0 => Some(t),
                    _ => Some(order_issue::Target::Block { bx: r.next() as u8, by: r.next() as u8 }),
                };
                let card = order_issue::card_in(a.s.world.rule_size(), 12, target, 0, 0, 1, 0);
                Org::Issue { lt: lt.0, card: Card::of(&card) }
            }
            1 => {
                // Only ask the world about real lieutenants; the driver must refuse the rest itself.
                let plans = if pool.contains(&lt) { order_issue::plan_lines(&a.s.world, lt) } else { Default::default() };
                let plan = match plans.get(r.below(plans.len() + 1)) {
                    Some(p) => p.id,
                    None => r.next() as i32,
                };
                Org::Cancel { lt: lt.0, plan, bomb: None }
            }
            2 => Org::Wage { who: lt.0, wage: [0, 1, 50, 998, 999, 1000, u16::MAX][r.below(7)] },
            3 => Org::Offer { target: r.below(6) as u8, stance: r.below(7) as u8 },
            _ => Org::Weapon { holder: lt.0, row: r.below(12) as u8, op: [Res::Give, Res::Take, Res::Buy, Res::Sell][r.below(4)] },
        };
        let mut cmd = a.command(seat, vec![edit.clone()]);
        match r.below(10) {
            0 => cmd.seq = cmd.seq.wrapping_add(r.below(3) as u32).wrapping_sub(1),
            1 => cmd.week ^= 1 << r.below(32),
            2 => cmd.phase = Phase::Running,
            3 => cmd.seat ^= 1,
            _ => {}
        }
        let before = a.prefix();
        let ra = a.apply(from, &cmd);
        let rb = b.apply(from, &cmd);
        assert_eq!(ra, rb, "step {step}: {cmd:?}");
        match ra {
            Ok(results) => {
                // a well-formed request takes its place in the log, accepted or refused
                assert_eq!(a.prefix(), before + 1);
                assert_eq!((cmd.seat, cmd.phase), (from, Phase::Planning));
                if results[0].is_ok() {
                    accepted += 1;
                    let named = match &edit {
                        Org::Issue { lt, .. } | Org::Cancel { lt, .. } => Some(*lt),
                        Org::Wage { who, .. } => Some(*who),
                        Org::Weapon { holder, .. } => Some(*holder),
                        _ => None,
                    };
                    if let Some(id) = named {
                        assert!(own.contains(&ObjId(id)), "step {step}: {cmd:?}");
                    }
                }
            }
            Err(_) => assert_eq!(a.prefix(), before, "a malformed request takes no place in the log"),
        }
        if step % 50 == 0 {
            assert_eq!(a.digest(), b.digest(), "step {step}");
        }
    }
    assert!(accepted > 20, "too few accepted commands to mean much: {accepted}");
    assert_eq!(a.digest(), b.digest());
    // Ready seals each seat's last request; after both, nothing more is accepted.
    for d in [&mut a, &mut b] {
        let last = [d.last(0), d.last(1)];
        assert!(d.ready(0, last[0] + 1).is_err());
        d.ready(0, last[0]).unwrap();
        d.ready(1, last[1]).unwrap();
        let lt = lieutenants(d, d.roster.gangs[0] as usize)[0];
        let late = d.command(0, vec![Org::Wage { who: lt.0, wage: 1 }]);
        assert!(d.apply(0, &late).is_err());
        assert_eq!(d.phase, Phase::Sealed);
    }
    assert_eq!(a.digest(), b.digest());
}
