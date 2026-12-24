// SPDX-License-Identifier: GPL-3.0-or-later
//! How policemen and FBI agents notice gang hoods (docs/systems/patrols.md, "Noticing").
//!
//! Every officer keeps the actor's four-slot "seen" list (`+0x2C`, count = bits 5–6 of `+0x28`, shared with the
//! hoods' look-around of behaviour.md). His goal engine fills it by scanning the tiles around him
//! ([`ring_scan_order`] when standing, [`cone_scan_order`] when walking) and calling [`consider`] for every hood
//! on a street tile; [`pick_target`] then names the one he acts on.

use crate::behaviour::seen_list_add;

/// Which force an officer belongs to: the two copies of the code differ in one test ([`lone_hood_listed`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Force {
    /// Policeman 0x11 / detective 0x12 (0x516A70 / 0x743CE0 family).
    Police,
    /// FBI agent 0x13 / leader 0x14 (0x425A90 / 0x5815C0 family).
    Fbi,
}

/// What [`consider`] needs to know about a hood on a scanned tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    /// Not killed / replaced (life state 0, `+0x24 & 0x38000000 == 0`).
    pub alive: bool,
    /// Virtual `+0xB4` (`0x5DE530`; gangsters and lieutenants also ask their hoods, 0x4E0A20): the gang of the
    /// hood he is shooting at, 0xF for a non-hood target, −1 when he is not shooting.
    pub shooting_at: i32,
    /// `+0x84`: bits 0–4 gang (0xF none), 0x20 cop killer, 0x40 wanted, 0x80 arrested.
    pub flags_84: u32,
    /// His current goal is a shoot goal (kind 3) — with or without a target.
    pub shoot_goal: bool,
    /// Virtual `+0x40` of the officer (`0x5A4060`): he is already in the officer's seen list.
    pub listed: bool,
    /// `Pos_line_of_sight` 0x609200 from the officer.
    pub in_sight: bool,
}

/// `Police_consider` 0x519A30 (`this` = the officer, argument = a hood on a scanned tile): whether he goes into
/// the officer's seen list (the FBI's 0x428060 is [`consider_fbi`]).
/// - A hood who is shooting (virtual `+0xB4` ≠ −1) is always listed — dead or alive, seen or not, bribed or not.
/// - Otherwise nobody of a gang that has the officer on its payroll (`+0x90` bit `gang`, gangs 0–3 only).
/// - A wanted (0x40) or cop-killer (0x20) hood not yet arrested: listed when alive, not yet listed and in sight.
/// - Anyone else (also an arrested one): only with a shoot goal (that has no target, else `+0xB4` would have
///   caught it), alive, not yet listed, in sight.
pub fn consider(payroll: u8, s: &Seen) -> bool {
    if s.shooting_at != -1 {
        return true;
    }
    let gang = s.flags_84 & 0x1F;
    // bits 4..7 of `payroll`: gangs 4..7 of a game of more gangs (run 82 z; 0 in a game of up to four gangs)
    if gang < 8 && payroll & (1 << gang) != 0 {
        return false;
    }
    let eligible = s.alive && !s.listed && s.in_sight;
    if s.flags_84 & 0x60 != 0 && s.flags_84 & 0x80 == 0 {
        eligible
    } else {
        s.shoot_goal && eligible
    }
}

/// `Fbi_consider` 0x428060: not a copy of 0x519A30 (run 51 k, busy week sds.02 tick 5840). The FBI asks neither
/// virtual `+0xB4` (a shooting hood is not listed for that alone) nor the payroll `+0x90` nor the wanted / cop-killer
/// bits: a hood not arrested (`+0x84 & 0x80` clear) is listed when alive, not yet listed and in sight; an arrested
/// one only with a shoot goal (kind 3, with an order), alive, not yet listed and in sight.
pub fn consider_fbi(s: &Seen) -> bool {
    let eligible = s.alive && !s.listed && s.in_sight;
    if s.flags_84 & 0x80 == 0 {
        eligible
    } else {
        s.shoot_goal && eligible
    }
}

/// The officer's seen list: up to four people (`+0x2C`) and the 2-bit count (`+0x28` bits 5–6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeenList<T> {
    pub slots: [Option<T>; 4],
    pub count: u8,
}

impl<T: Copy> SeenList<T> {
    /// Adds a person the way 0x519A30 does: slot `count`, count + 1 with wrap-around (the 4th makes it 0 — the
    /// scans' "list full" test `(+0x28 & 0x60) < 0x80` can never fail; BUGS.md GB2, here for the police / FBI
    /// scans 0x519C30 / 0x519F20 / 0x4281C0 / 0x4284B0 too). `fix_gb2`: a full list (3) takes no one more.
    pub fn add(&mut self, p: T, fix_gb2: bool) {
        if let Some((slot, count)) = seen_list_add(self.count, fix_gb2) {
            self.slots[slot] = Some(p);
            self.count = count;
        }
    }

    /// The people the list currently counts (slots `0..count`).
    pub fn listed(&self) -> impl Iterator<Item = T> + '_ {
        self.slots[..usize::from(self.count & 3)].iter().filter_map(|s| *s)
    }

    /// `Actor_prune_seen` 0x5A3F10 (virtual `+0x48`): walks slots `0..count`; a person who is dead or no longer
    /// visible (`keep` false; the officer's virtual `+0x44`, [`can_see`]) is told (his virtual `+0x94` with the
    /// slot's 2-bit tag of `+0x51`, returned in `dropped`), the later slots move down and the count drops — and
    /// the walk goes on at the **next** index, so the person that moved into the freed slot is not checked this
    /// time (the same skip as GP2).
    pub fn prune(&mut self, mut keep: impl FnMut(T) -> bool) -> Vec<T> {
        let mut dropped = Vec::new();
        let mut i = 0;
        while i < usize::from(self.count & 3) {
            let p = self.slots[i];
            if p.is_some_and(&mut keep) {
                i += 1;
                continue;
            }
            if let Some(p) = p {
                dropped.push(p);
            }
            for k in i..3 {
                self.slots[k] = self.slots[k + 1];
            }
            self.count = self.count.wrapping_sub(1) & 3;
            i += 1;
        }
        dropped
    }
}

/// `Police_can_see` 0x5199B0 / `Fbi_can_see` 0x427FE0 (virtual `+0x44` of the officers): alive, not arrested
/// (`+0x84 & 0x80`), `|dx| < 10` and `|dy| < 10` tiles, and in line of sight.
pub fn can_see(alive: bool, flags_84: u32, dx: i32, dy: i32, in_sight: bool) -> bool {
    alive && flags_84 & 0x80 == 0 && dx.abs() < 10 && dy.abs() < 10 && in_sight
}

/// One person [`pick_target`] looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate<T> {
    pub id: T,
    /// Tile distance |dx| + |dy| from the officer.
    pub distance: i32,
    pub alive: bool,
}

/// The tail of `Police_pick_target` 0x51A8E0 / `Fbi_pick_target` 0x428E70, after the given person's group was
/// added and the scans ran: the pending person of the actor (`+0x48` with byte `+0x4C` = 0; a hood 0x1C / 0x1D /
/// 0x1F the officer can see — `pending`) is taken first (and cleared); otherwise the nearest (|dx| + |dy| < 10,
/// first one on ties) alive person of the seen list.
pub fn pick_target<T: Copy>(pending: Option<T>, listed: &[Candidate<T>]) -> Option<T> {
    if pending.is_some() {
        return pending;
    }
    let mut best = 10;
    let mut pick = None;
    for c in listed {
        if c.distance < best && c.alive {
            best = c.distance;
            pick = Some(c.id);
        }
    }
    pick
}

/// The head of 0x51A8E0 / 0x428E70 when a person `p` is given (re-acquiring a target): the list is emptied and
/// refilled with `p`'s group — the leader is `p` himself for a gangster 0x1C or a lieutenant 0x1F who leads
/// himself (`+0xC0 == p`), else `p`'s `+0xBC` (a plain hood's gangster; none for other types). The leader is
/// listed when visible and not arrested, then each of his hoods (`+0x114`) the same way (at most 10 kept, the
/// first 4 written, with the count wrapping as in [`SeenList::add`]). Without a leader `p` alone is a candidate:
/// see [`lone_hood_listed`].
pub fn group_leader(p_type: u8, p_is_self_led: bool, p_has_leader: bool) -> GroupLead {
    match p_type {
        0x1C => GroupLead::Himself,
        0x1F if p_is_self_led => GroupLead::Himself,
        0x1D | 0x1F if p_has_leader => GroupLead::HisLeader,
        _ => GroupLead::Alone,
    }
}

/// Who heads the group [`group_leader`] lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupLead {
    Himself,
    HisLeader,
    Alone,
}

/// A given person without a group leader (a plain hood 0x1D without gangster, a lieutenant whose `+0xBC` is 0,
/// or any other type): the FBI lists him when it can see him, he is not (a hood type and arrested) and of type
/// 0x1C / 0x1D / 0x1F. The police copy tests `Is_hood_type(p) == 0` **and** arrested instead — impossible for
/// those three types, so the police never re-acquire such a hood (original bug, proposed GP4; `fix_gp4` uses the
/// FBI test).
pub fn lone_hood_listed(force: Force, visible: bool, p_type: u8, flags_84: u32, fix_gp4: bool) -> bool {
    if !visible || !matches!(p_type, 0x1C | 0x1D | 0x1F) {
        return false;
    }
    let is_hood = (0x1A..0x20).contains(&p_type);
    match (force, fix_gp4) {
        (Force::Police, false) => !is_hood && flags_84 & 0x80 != 0,
        _ => !is_hood || flags_84 & 0x80 == 0,
    }
}

/// The tiles the standing scan 0x519C30 / 0x4281C0 looks at, in order (offsets from the officer's tile): his own
/// tile, then for each ring r = 1..9 the left and right columns interleaved (`(−r, i)`, `(r, i)` for i = −r..=r),
/// then the top and bottom rows without the corners (`(i, −r)`, `(i, r)` for i = −r+1..r−1) — the order of the
/// hoods' look-around (behaviour.md). Only street tiles (kind 0) are looked at; every hood (types 0x1A..0x1F) on
/// them goes through [`consider`].
pub fn ring_scan_order() -> Vec<(i16, i16)> {
    crate::behaviour::look_around_order()
}

/// [`ring_scan_order`] built once (run 64 b: the officers' scan runs every tick).
pub fn ring_scan_order_static() -> &'static [(i16, i16)] {
    static V: std::sync::OnceLock<Vec<(i16, i16)>> = std::sync::OnceLock::new();
    V.get_or_init(ring_scan_order)
}

/// [`cone_scan_order`] built once for the directions −1..=1 (run 64 b); other values are built each time.
pub fn cone_scan_order_cached(dx: i16, dy: i16) -> std::borrow::Cow<'static, [(i16, i16)]> {
    static V: std::sync::OnceLock<Vec<Vec<(i16, i16)>>> = std::sync::OnceLock::new();
    if !((-1..=1).contains(&dx) && (-1..=1).contains(&dy)) {
        return std::borrow::Cow::Owned(cone_scan_order(dx, dy));
    }
    let t = V.get_or_init(|| (0..9).map(|k| cone_scan_order(k / 3 - 1, k % 3 - 1)).collect());
    std::borrow::Cow::Borrowed(&t[((dx + 1) * 3 + dy + 1) as usize])
}

/// The tiles the walking scan 0x519F20 / 0x4284B0 (arguments = the walk goal's direction `dx`, `dy`, each −1, 0
/// or 1) looks at, in order. Diagonal (both non-zero): 4 tiles along the direction from his own, then six
/// widening steps: the odd steps move the "left" start by (+dx, +dy) on x… — the exact code, rows of 4 tiles each:
/// step s = 1..6: odd s: `a += (dx, 0)`, `b += (0, dy)`… see [`cone_scan_order`]'s body. Straight (one of them 0,
/// or both 0): 5 tiles ahead from his own, then 4 rows of 4 tile pairs fanning out to both sides.
pub fn cone_scan_order(dx: i16, dy: i16) -> Vec<(i16, i16)> {
    let mut v = Vec::new();
    if dx != 0 && dy != 0 {
        // 0x519F20 diagonal branch: (local_30, local_2c) walks 4 tiles from (0, 0).
        for k in 0..4 {
            v.push((dx * k, dy * k));
        }
        // local_10 / local_c (x, y of start A) and local_8 / local_4 (start B), all at (0, 0).
        let (mut ax, mut ay, mut bx, mut by) = (0i16, 0i16, 0i16, 0i16);
        for s in 1..7 {
            if s & 1 == 0 {
                bx -= dx; // local_8 -= dx
                ay -= dy; // local_c -= dy
            } else {
                by += dy; // local_4 += dy
                ax += dx; // local_10 += dx
            }
            // per step 4 pairs: first (bx, by) + k·(dx, dy), then (ax, ay) + k·(dx, dy)
            for k in 0..4 {
                v.push((bx + dx * k, by + dy * k));
                v.push((ax + dx * k, ay + dy * k));
            }
        }
    } else {
        for k in 0..5 {
            v.push((dx * k, dy * k));
        }
        // local_8/local_4 (start A) += (dy, dx); local_10/local_c (start B) -= (dy, dx); 4 rows of 4 pairs
        let (mut ax, mut ay, mut bx, mut by) = (0i16, 0i16, 0i16, 0i16);
        for _ in 0..4 {
            ax += dy;
            ay += dx;
            bx -= dy;
            by -= dx;
            for k in 0..4 {
                v.push((ax + dx * k, ay + dy * k));
                v.push((bx + dx * k, by + dy * k));
            }
        }
    }
    v
}

/// When the goal engine of a policeman / agent (0x516A70 / 0x425A90) runs the noticing steps. `tick` is the
/// person's own counter `+0x44` (a byte) **after** the increment the goal does (stop goals count it themselves;
/// walk goals use the value as it is).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// Nothing this tick.
    None,
    /// Prune the list and scan (virtual `+0x48`, then [`ring_scan_order`] / [`cone_scan_order`]).
    Scan,
    /// [`pick_target`] and react (walk goals: virtual `+0xFC` for a cop killer, `+0x100` otherwise).
    React,
}

/// Policeman, stop goal (kind 1): `+0x44` += 1, every 32nd tick (`& 0x1F == 0`) prune + scan.
/// Walk goal (kind 2): every 32nd with an offset (`(+0x44 + 0x10) & 0x1F == 0`) prune + scan, every 64th
/// (`& 0x3F == 0`) pick + react. FBI agents: the same, but the walk goal's scan is every 18th tick
/// (`+0x44 % 0x12 == 0`; decided run 48 b: 0x425A90 tests byte `+0x44` `% 0x12` and calls vt `+0x58`, beside the
/// `% 0xC` and `& 0x3F` tests of the same function).
pub fn checks(force: Force, goal_kind: u8, tick: u8) -> Vec<Check> {
    let mut v = Vec::new();
    match goal_kind {
        1 if tick & 0x1F == 0 => v.push(Check::Scan),
        2 => {
            let scan = match force {
                Force::Police => tick.wrapping_add(0x10) & 0x1F == 0,
                Force::Fbi => tick % 0x12 == 0,
            };
            if scan {
                v.push(Check::Scan);
            }
            if tick & 0x3F == 0 {
                v.push(Check::React);
            }
        }
        _ => {}
    }
    if v.is_empty() {
        v.push(Check::None);
    }
    v
}

/// What a walking policeman does with the person [`pick_target`] gave him (0x516A70, walk goal): a hood
/// (0x1A..0x1D, 0x1F) flagged cop killer (0x20) is shot at (virtual `+0xFC`: `Police_open_fire` 0x516770 — an
/// order of type 3 against him unless he is already shooting; the detective's 0x7457B0 also turns his whole squad
/// on him); anyone else is reported (virtual `+0x100`: a squad member passes him to his detective, message 7
/// through 0x745E30, when the detective has no order or a patrol order; the detective himself runs
/// [`super::arrest::stops`]). FBI agents (0x425A90) only shoot cop killers and walk on otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reaction {
    Shoot,
    Report,
    Ignore,
}

pub fn reaction(force: Force, target_type: u8, flags_84: u32) -> Reaction {
    let hood = matches!(target_type, 0x1A..=0x1D | 0x1F);
    match force {
        Force::Police if hood && flags_84 & 0x20 != 0 => Reaction::Shoot,
        Force::Police => Reaction::Report,
        Force::Fbi if hood && flags_84 & 0x20 != 0 => Reaction::Shoot,
        Force::Fbi => Reaction::Ignore,
    }
}

#[cfg(test)]
mod fbi_consider_tests {
    use super::*;

    fn seen(flags_84: u32, shooting_at: i32, shoot_goal: bool, in_sight: bool) -> Seen {
        Seen { alive: true, shooting_at, flags_84, shoot_goal, listed: false, in_sight }
    }

    /// Run 51 k (busy week sds.02 tick 5840): agent 0x125d listed hood 0x1B62 of gang 0 (`+0x84` = 0x200140) although
    /// gang 0 has him on its payroll (`+0x90` = 1); the police test refuses him.
    #[test]
    fn fbi_ignores_payroll_and_shooting() {
        let s = seen(0x20_0140, -1, false, true);
        assert!(!consider(1, &s));
        assert!(consider_fbi(&s));
        // a plain hood (no wanted bits) without a shoot goal: the FBI lists him, the police not
        assert!(consider_fbi(&seen(0x2, -1, false, true)));
        assert!(!consider(0, &seen(0x2, -1, false, true)));
        // shooting but out of sight: police yes, FBI no
        assert!(consider(0, &seen(0x2, 1, false, false)));
        assert!(!consider_fbi(&seen(0x2, 1, false, false)));
        // arrested: only with a shoot goal
        assert!(!consider_fbi(&seen(0x82, -1, false, true)));
        assert!(consider_fbi(&seen(0x82, -1, true, true)));
    }
}

#[cfg(test)]
mod lone_hood_tests {
    use super::*;

    /// BUGS.md GP4: the police test is the wrong way round, so no lone hood is ever listed. With the fix it is the
    /// FBI's test: seen and not arrested.
    #[test]
    fn gp4_police_list_a_lone_hood_as_the_fbi_does() {
        for p_type in [0x1C, 0x1D, 0x1F] {
            for flags in [0, 0x80] {
                assert!(!lone_hood_listed(Force::Police, true, p_type, flags, false), "type {p_type:#x}: never");
                let free = flags & 0x80 == 0;
                assert_eq!(lone_hood_listed(Force::Police, true, p_type, flags, true), free, "type {p_type:#x}");
                for fix in [false, true] {
                    assert_eq!(lone_hood_listed(Force::Fbi, true, p_type, flags, fix), free, "FBI, type {p_type:#x}");
                    assert!(!lone_hood_listed(Force::Police, false, p_type, flags, fix), "out of sight");
                }
            }
        }
        assert!(!lone_hood_listed(Force::Police, true, 0x1E, 0, true), "a civilian manager is no hood to follow");
    }
}
