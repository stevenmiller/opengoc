// SPDX-License-Identifier: GPL-3.0-or-later
//! The save -> reload round-trip check behind the `reload` play-script command.
//!
//! The original's loader resolves every stored object id while it loads, through its object table and its
//! crime-event / chunk-20 lookups: an id that resolves to nothing becomes NULL, and the next save writes "absent" or
//! id 0 for it. A world that still holds references to objects the loader cannot find therefore writes a shorter
//! chunk 12 on its first reload. The three normalisers in this module reproduce those loader-side losses on a copy
//! first, so every *other* difference is still compared:
//! - retired cars: the weekly detective step retires each detective's car into game list `+0x24` and the weekly
//!   cleanup deletes it, while junction queues (game `+0x6F78[i]`) and route steps still name it;
//! - list `+0x24` objects aged 2: while a load resolves, a crime event has no victim `+0x44` yet, so the victim
//!   counter is 0 and those objects are not found (see [`lost_findable`]);
//! - `docs/BUGS.md` GW5: a type-0x23 event entry (`+0x9C`) whose crime event was deleted (see
//!   [`normalise_deleted_t23_events`]);
//! - `docs/BUGS.md` GX12: a destroyed building left in a gang's owner list `+0x21C` (see
//!   [`normalise_freed_owner_tiles`]);
//! - `docs/BUGS.md` GW13: a replaced police chief's item lists still naming officers who died (see
//!   [`normalise_retired_police_items`]).
//!
//! [`check`] compares the live world's save with its first and second reload:
//! 1. every chunk except 12 is byte-identical (chunk 2 stores the generator's next value; the reload reseeds the
//!    generator from the stored seed, so the reloaded save is set back to that seed before the bytes compare);
//! 2. chunk 12 differs only by dropped by-id references (`Some(id)` -> `None`, report `Id(id)` / `Kind9(id)` -> 0,
//!    an id left out of an `ids_*` list, an actor seen list with fewer entries);
//! 3. every reference the reload could not resolve is one the live world's own load-time lookup cannot find either,
//!    so the reload lost nothing it should have kept;
//! 4. the second reload writes exactly the first reload's bytes (the loss is a fixed point).
//!
//! The simulator's soak tests keep their own copy of this check; this copy is what the game binary links, so the
//! command works from a build of the game alone. Keep the two in step when the check changes.

#![allow(dead_code)]

use formats::chunks::Chunk;
use formats::save::Save;
use sim::world::{Lookup, ObjData, Ref, World};

/// The outcome of a [`check`] that passed.
pub struct Reloaded {
    /// The world loaded from the live world's save.
    pub world: World,
    /// References the reload dropped (step 2.).
    pub drops: usize,
    /// Type-0x23 event entries left out as the loader does (GW5).
    pub gw5: usize,
    /// Officer entries of a replaced police chief's records left out as the loader does (GW13).
    pub gw13: usize,
    /// Freed tiles of the gangs' owner lists `+0x21C` left out as the loader does (GX12).
    pub gx12: usize,
    /// References of the reloaded world its lookups did not resolve (each tested by 3.; equals `drops` when every
    /// dropped reference is held as a link).
    pub unresolved: usize,
}

/// The chunks and the packed file of a save: the chunk list compares field by field, the file proves the container's
/// bytes (a Fan large city carries its own layout record; an original-size city's file is the plain chunk packing).
fn write(s: &Save) -> Result<(Vec<Chunk>, Vec<u8>), String> {
    let chunks = formats::save::write_chunks::chunks(s);
    let file = formats::save::write::save_file(s, None).map_err(|e| format!("write: {e}"))?;
    Ok((chunks, file))
}

/// Parse and load a written file the way the soaks load it: `load` is the game's own `World::from_save` without
/// `after_game_load` (whose loader draws would move the chunk-2 seed the check compares). Returns the world and the
/// save it writes back.
fn reload(file: &[u8], load: &dyn Fn(Save) -> Result<World, String>) -> Result<(World, Save), String> {
    let (parsed, _) = formats::save::parse_fan(file).map_err(|e| format!("re-parse: {e}"))?;
    let raw = parsed.raw.clone();
    let w = load(parsed)?;
    let s = w.to_save(raw);
    Ok((w, s))
}

/// The reloaded world's chunk-2 seed must be the next value of the generator the loader reseeded with the stored
/// one; then it is set to `before`'s so the bytes compare.
fn reseed(before: &Save, after: &mut Save) -> Result<(), String> {
    let want = sim::rng::GameRng::after_load(before.game.city.seed).save_value();
    let got = std::mem::replace(&mut after.game.city.seed, before.game.city.seed);
    if got != want {
        return Err(format!("reloaded world writes chunk-2 seed {got} (want {want})"));
    }
    Ok(())
}

/// The first chunk that differs (skipping `skip`'s id) with its byte offset and length, as text.
fn first_chunk_diff(a: &[Chunk], b: &[Chunk], skip: Option<u8>) -> Option<String> {
    if a.len() != b.len() {
        return Some(format!("{} chunks vs {}", a.len(), b.len()));
    }
    a.iter().zip(b).filter(|(x, _)| Some(x.id) != skip).find(|(x, y)| x.data != y.data).map(|(x, y)| {
        let i = x.data.iter().zip(&y.data).position(|(p, q)| p != q).unwrap_or(x.data.len().min(y.data.len()));
        format!("chunk {} differs at byte {i:#x} (len {} vs {})", x.id, x.data.len(), y.data.len())
    })
}

/// Saves `w`, loads the save with `load`, saves and loads again, and checks steps 1.-4. of the module docs. `raw`:
/// the chunk list of the file `w` came from (chunk order and flags). The live world is not changed.
pub fn check(w: &World, raw: &[Chunk], load: &dyn Fn(Save) -> Result<World, String>) -> Result<Reloaded, String> {
    let mut live = w.clone();
    let gw5 = normalise_deleted_t23_events(&mut live);
    let gw13 = normalise_retired_police_items(&mut live);
    let gx12 = normalise_freed_owner_tiles(&mut live);
    let s1 = live.to_save(raw.to_vec());
    // The save writes the live generator's next value into chunk 2.
    if s1.game.city.seed != w.rng.save_value() {
        return Err(format!("chunk 2 seed {} is not the live generator's next value {}", s1.game.city.seed, w.rng.save_value()));
    }
    let (c1, f1) = write(&s1)?;
    let (w2, mut s2) = reload(&f1, load)?;
    reseed(&s1, &mut s2)?;
    let (c2, f2) = write(&s2)?;
    // 1. every chunk but 12 is byte-identical.
    if let Some(d) = first_chunk_diff(&c1, &c2, Some(12)) {
        return Err(format!("reload 1 vs the live world: {d}"));
    }
    // 2. chunk 12 may only have lost by-id references.
    let drops = if s1.refs != s2.refs {
        only_drops(&format!("{:?}", s1.refs), &format!("{:?}", s2.refs))
            .map_err(|m| format!("reload 1 vs the live world: chunk 12 differs by more than dropped references: {m}"))?
    } else {
        0
    };
    // 3. nothing the live world's own load-time lookup finds may be lost.
    let (lost, unresolved) = lost_findable(&live, &w2);
    if !lost.is_empty() {
        return Err(format!("the reload lost {} reference(s) the live world's load-time lookup finds:\n  {}", lost.len(),
            lost.iter().take(12).cloned().collect::<Vec<_>>().join("\n  ")));
    }
    // 4. the second reload writes the first reload's bytes.
    let (_, mut s3) = reload(&f2, load)?;
    reseed(&s2, &mut s3).map_err(|m| format!("reload 2: {m}"))?;
    let (c3, f3) = write(&s3)?;
    if f3 != f2 {
        return Err(format!("reload 2 vs reload 1: {}", first_chunk_diff(&c2, &c3, None).unwrap_or_else(|| "container bytes differ".into())));
    }
    Ok(Reloaded { world: w2, drops, gw5, gw13, gx12, unresolved })
}

/// Step 3.: the references the reloaded world could not resolve (the lookups `World::ref_id` writes as absent) whose
/// id the live world's load-time lookup does find, as text; and how many unresolved references were tested.
pub fn lost_findable(live: &World, w2: &World) -> (Vec<String>, usize) {
    // The load-time view of the live world: while a load resolves the references no crime event has its victim
    // `+0x44` yet, so the victim counter is 0 and list `+0x24` objects aged 2 are not found.
    let mut c = live.clone();
    for o in c.objects.iter_mut() {
        if matches!(o.data, ObjData::CrimeEvent(_)) {
            o.links.retain(|l| l.field != "+0x44");
        }
    }
    c.reindex();
    let (mut out, mut tested) = (Vec::new(), 0);
    let mut test = |what: &dyn Fn() -> String, r: Ref| {
        let Ref::Unresolved { id, lookup } = r else { return };
        if !matches!(lookup, Lookup::ById | Lookup::EventOf21 | Lookup::EventOf22 | Lookup::AnyEvent | Lookup::Chunk20) {
            return;
        }
        tested += 1;
        if let Some(o) = c.find(id, lookup) {
            out.push(format!("{}: id {id} ({lookup:?}) is live obj#{} {:?}", what(), o.0, c.obj(o).class));
        }
    };
    for (i, o) in w2.objects.iter().enumerate() {
        for l in &o.links {
            test(&|| format!("obj#{i} {:?} id {:?} {} {:?}", o.class, o.game_id, l.field, l.at), l.target);
        }
    }
    for l in &w2.game_links {
        test(&|| format!("game {} {:?}", l.field, l.at), l.target);
    }
    for t in &w2.tile_links {
        test(&|| format!("tile {}/{} +0x2C", t.block, t.tile), t.f_2c);
        test(&|| format!("tile {}/{} +0x30", t.block, t.tile), t.f_30);
    }
    for (g, s) in w2.gangs.iter().enumerate() {
        test(&|| format!("gang {g} stats +0x88"), s.stats_88);
    }
    (out, tested)
}

/// Two `Debug` dumps of chunk 12 that are equal except for dropped by-id references (`Some(id)` -> `None`, a report
/// `Id(id)` / `Kind9(id)` -> `0`; kind 9 is the `AnyEvent` lookup, which `World::ref_id` also writes as 0 when it is
/// unresolved; an id left out of an `ids_*` list; an actor seen list with fewer entries). Returns how many drops
/// were skipped, or the first other difference with its byte offsets and a little context.
pub fn only_drops(before: &str, after: &str) -> Result<usize, String> {
    let (b, a) = (before.as_bytes(), after.as_bytes());
    let (mut i, mut j, mut dropped) = (0, 0, 0);
    let digits = |s: &[u8], k: usize| s[k..].iter().take_while(|c| c.is_ascii_digit()).count();
    let ctx = |s: &str, k: usize| {
        let lo = s.floor_char_boundary(k.saturating_sub(160));
        let hi = s.ceil_char_boundary((k + 80).min(s.len()));
        s[lo..hi].to_string()
    };
    let fail = |i: usize, j: usize, dropped: usize| {
        Err(format!("after {dropped} drop(s), before byte {i} / after byte {j}:\n    before ...{}\n    after  ...{}",
            ctx(before, i), ctx(after, j)))
    };
    loop {
        if i == b.len() && j == a.len() {
            return Ok(dropped);
        }
        if i < b.len() && j < a.len() && b[i] == a[j] {
            i += 1;
            j += 1;
            continue;
        }
        while i > 0 && j > 0 && b[i - 1].is_ascii_alphanumeric() {
            i -= 1;
            j -= 1;
        }
        if b[i..].starts_with(b"Some(") && a[j..].starts_with(b"None") {
            let n = digits(b, i + 5);
            if n == 0 || b.get(i + 5 + n) != Some(&b')') {
                return fail(i, j, dropped);
            }
            i += 5 + n + 1;
            j += 4;
        } else if (b[..i].ends_with(b"Id(") || b[..i].ends_with(b"Kind9(")) && a[j..].starts_with(b"0)") {
            let n = digits(b, i);
            if n == 0 || b.get(i + n) != Some(&b')') {
                return fail(i, j, dropped);
            }
            i += n + 1;
            j += 2;
        } else if let Some((skip_b, skip_a)) = seen_list_drop(b, a, i, j) {
            i += skip_b;
            j += skip_a;
        } else if let Some((skip_b, skip_a)) = list_id_drop(b, a, i, j) {
            i += skip_b;
            j += skip_a;
        } else {
            return fail(i, j, dropped);
        }
        dropped += 1;
    }
}

/// An actor's seen list (`ActorRefs { .., count: n, f_2c: [..] }` at `+0x2C..` with its count) that lost ids on the
/// reload: the writer (`refs_out::r_actor`) leaves out the not-alive entries and writes the count of the rest. A
/// candidate who is alive in no list but still sits in two hoods' seen lists is found on reload only as an older
/// retired copy of the same id, so the re-save leaves him out. `i` / `j` are at the first differing digit of the
/// count; returns the bytes to skip in each (up to the list's `]`).
fn seen_list_drop(b: &[u8], a: &[u8], i: usize, j: usize) -> Option<(usize, usize)> {
    const HEAD: &[u8] = b"count: ";
    if !b[..i].ends_with(HEAD) || !a[..j].ends_with(HEAD) {
        return None;
    }
    let seg = |s: &[u8], k: usize| -> Option<(usize, Vec<u32>, usize)> {
        let n = s[k..].iter().take_while(|c| c.is_ascii_digit()).count();
        let count: usize = std::str::from_utf8(&s[k..k + n]).ok()?.parse().ok()?;
        let rest = s[k + n..].strip_prefix(b", f_2c: [")?;
        let end = rest.iter().position(|&c| c == b']')?;
        let ids = std::str::from_utf8(&rest[..end]).ok()?;
        let ids: Vec<u32> = if ids.is_empty() { vec![] } else { ids.split(", ").map(|x| x.parse().ok()).collect::<Option<_>>()? };
        Some((count, ids, n + b", f_2c: [".len() + end))
    };
    let (cb, lb, sb) = seg(b, i)?;
    let (ca, la, sa) = seg(a, j)?;
    if cb != lb.len() || ca != la.len() || la.len() >= lb.len() {
        return None;
    }
    // `la` is `lb` with some entries left out (the same person can be listed twice).
    let mut it = lb.iter();
    la.iter().all(|x| it.any(|y| y == x)).then_some((sb, sa))
}

/// A by-id list (`ids_*: [..]`, e.g. a crime event's perpetrators `+0x10`) that lost an element: the writer leaves
/// unresolved entries out (`World::ref_id`). `i` / `j` are the first differing token of `b` / `a`; returns how many
/// bytes of each to skip (the dropped id and its separator).
fn list_id_drop(b: &[u8], a: &[u8], i: usize, j: usize) -> Option<(usize, usize)> {
    let digits = |s: &[u8], k: usize| s[k..].iter().take_while(|c| c.is_ascii_digit()).count();
    // inside a list of numbers whose field is named `ids_*`
    let k = b[..i].iter().rposition(|&c| c == b'[')?;
    if !b[k + 1..i].iter().all(|&c| c.is_ascii_digit() || c == b',' || c == b' ') {
        return None;
    }
    let name_end = k.checked_sub(2).filter(|&e| &b[e..k] == b": ")?;
    let name_start = b[..name_end].iter().rposition(|&c| !(c.is_ascii_alphanumeric() || c == b'_')).map_or(0, |p| p + 1);
    if !b[name_start..name_end].starts_with(b"ids") {
        return None;
    }
    let n1 = digits(b, i);
    if n1 == 0 {
        return None;
    }
    let rest = &b[i + n1..];
    if rest.starts_with(b", ") {
        // the last element dropped: `[x, id]` -> `[x]`
        let n2 = digits(b, i + n1 + 2);
        if n2 > 0 && b.get(i + n1 + 2 + n2) == Some(&b']') && a[j..].starts_with(&b[i..i + n1]) && a.get(j + n1) == Some(&b']') {
            return Some((n1 + 2 + n2, n1));
        }
        // a first / middle element dropped: `[id, y]` -> `[y]`
        return Some((n1 + 2, 0));
    }
    // the only element dropped: `[id]` -> `[]`
    (rest.starts_with(b"]") && b[i - 1] == b'[').then_some((n1, 0))
}

/// The original's own save -> reload loss (`docs/BUGS.md` GW5): a crime event deleted by the police or F.B.I. weekly
/// (state 3 with timer 0, state 6, pending duplicate) stays in the event list `+0x9C` of every type-0x23 object it
/// was announced to; nothing removes it there but the group tick handing it out. The writer stores its `+0x20` / id,
/// the loader looks the id up in the police or F.B.I. event list and skips the entry when nothing has that id (event
/// ids repeat, so another live event with the same id can take its place instead). The copy loses those entries the
/// way the loader does, so every other difference is still compared. Returns how many were left out.
pub fn normalise_deleted_t23_events(w: &mut World) -> usize {
    w.reindex();
    let mut n = 0;
    for t in w.lists.t23.clone() {
        let lost = |w: &World, l: &sim::world::Link| {
            let Ref::To(e) = l.target else { return false };
            let lk = if l.at[1] == 0 { Lookup::EventOf21 } else { Lookup::EventOf22 };
            w.is_removed(e) && matches!(w.obj(e).data, ObjData::CrimeEvent(_)) && w.obj(e).game_id.is_some_and(|id| w.find(id, lk).is_none())
        };
        let drop: Vec<bool> = w.obj(t).links.iter().map(|l| l.field == "+0x9C" && lost(w, l)).collect();
        if !drop.contains(&true) {
            continue;
        }
        let o = w.obj_mut(t);
        let mut k = 0;
        o.links.retain(|_| {
            k += 1;
            !drop[k - 1]
        });
        let mut list: Vec<&mut sim::world::Link> = o.links.iter_mut().filter(|l| l.field == "+0x9C").collect();
        list.sort_by_key(|l| l.at[0]);
        for (i, l) in list.into_iter().enumerate() {
            l.at[0] = i as u32;
        }
        n += drop.iter().filter(|&&d| d).count();
    }
    n
}

/// The original's own save -> reload loss (`docs/BUGS.md` GX12): a building destroyed while a gang's owner list
/// `+0x21C` still holds it leaves a freed tile pointer there (`building_remove::FREED_TILE` in the port); the save
/// writes the freed block's off-map bytes (255, 255 in the port) and the loader's kind filter drops it (the check's
/// load, without `after_game_load`, does not run that filter, so the copy loses those entries first). Returns how
/// many.
pub fn normalise_freed_owner_tiles(w: &mut World) -> usize {
    let mut n = 0;
    for g in &mut w.gangs {
        let before = g.tiles.tiles_21c.len();
        g.tiles.tiles_21c.retain(|&p| p != sim::building_remove::FREED_TILE);
        n += before - g.tiles.tiles_21c.len();
    }
    n
}

/// The original's own save -> reload loss (`docs/BUGS.md` GW13): when a police chief dies, the old chief's detective
/// and policeman lists move to the new chief but not the 24 item lists (the business records, kind 3 / 8); the old
/// object is retired into game list `+0x24` with them. The weekly dead-entry drop works on the current chief (game
/// `+0x29C`) only, so a record of the old chief keeps an officer who dies until the weekly cleanup deletes him, while
/// the old chief itself stays (its victim counter `+0x50` keeps it out of the ageing). The writer then saves the
/// deleted officer's id and the loader finds nothing, so the entry is left out. The copy loses the officer entries of
/// every replaced chief's records whose officer is deleted or dead (life state not 0), and a dead or retired person's
/// `+0x8C` naming a deleted police / F.B.I. object (the same family: he died before the chief, so the list moves
/// passed him by), so every other difference is still compared. Returns how many were left out.
pub fn normalise_retired_police_items(w: &mut World) -> usize {
    let cur = w.lists.t21;
    let mut n = 0;
    for i in 0..w.objects.len() {
        let p = sim::world::ObjId(i as u32);
        if Some(p) == cur || w.is_removed(p) || !matches!(w.obj(p).data, ObjData::T21(_)) {
            continue;
        }
        let gone = |w: &World, l: &sim::world::Link| {
            l.field == "items.+8" && l.target.obj().is_some_and(|o| w.is_removed(o) || w.obj(o).data.life_state().is_some_and(|s| s != 0))
        };
        let drop: Vec<bool> = w.obj(p).links.iter().map(|l| gone(w, l)).collect();
        if !drop.contains(&true) {
            continue;
        }
        n += drop.iter().filter(|&&d| d).count();
        let links = &mut w.obj_mut(p).links;
        let mut k = 0;
        links.retain(|_| {
            k += 1;
            !drop[k - 1]
        });
        // the positions inside each record's officer list
        let mut next: std::collections::HashMap<(u32, u32), u32> = std::collections::HashMap::new();
        for l in links.iter_mut().filter(|l| l.field == "items.+8") {
            let j = next.entry((l.at[0], l.at[1])).or_insert(0);
            l.at[2] = *j;
            *j += 1;
        }
    }
    // a dead or retired person's `+0x8C` naming a deleted police / F.B.I. object (he died before the chief, so the
    // moves of the chief-die routines passed him by, and the old chief was deleted first).
    for i in 0..w.objects.len() {
        let p = sim::world::ObjId(i as u32);
        if w.is_removed(p) || w.obj(p).data.life_state().is_none_or(|s| s == 0) {
            continue;
        }
        let gone = |w: &World, l: &sim::world::Link| {
            l.field == "+0x8C" && l.target.obj().is_some_and(|o| w.is_removed(o) && matches!(w.obj(o).data, ObjData::T21(_) | ObjData::T22(_)))
        };
        let k = w.obj(p).links.iter().filter(|l| gone(w, l)).count();
        if k > 0 {
            let drop: Vec<bool> = w.obj(p).links.iter().map(|l| gone(w, l)).collect();
            let mut j = 0;
            w.obj_mut(p).links.retain(|_| {
                j += 1;
                !drop[j - 1]
            });
            n += k;
        }
    }
    n
}

/// Every chunk-12 entry the reload writes differently from the live world, as text (section, index, the first
/// differing place with some context, and the drops in the entry): the `reload` command's detailed diagnostic.
pub fn list_drops(a: &formats::save::refs::Refs, b: &formats::save::refs::Refs) -> Vec<String> {
    let mut out = Vec::new();
    let mut show = |sec: &str, i: usize, x: &str, y: &str| {
        let p = x.bytes().zip(y.bytes()).position(|(p, q)| p != q).unwrap_or(x.len().min(y.len()));
        let cut = |s: &str| {
            let lo = s.floor_char_boundary(p.saturating_sub(160));
            let hi = s.ceil_char_boundary((p + 40).min(s.len()));
            s[lo..hi].to_string()
        };
        let n = match only_drops(x, y) {
            Ok(n) => format!("{n} drop(s)"),
            Err(_) => "NOT ONLY DROPS".into(),
        };
        out.push(format!("{sec}[{i}] {n}:\n   live   ...{}\n   reload ...{}", cut(x), cut(y)));
    };
    macro_rules! vecs {
        ($($f:ident),*) => {$(
            if a.$f.len() != b.$f.len() {
                show(stringify!($f), usize::MAX, &format!("len {}", a.$f.len()), &format!("len {}", b.$f.len()));
            }
            for (i, (x, y)) in a.$f.iter().zip(&b.$f).enumerate() {
                if x != y {
                    show(stringify!($f), i, &format!("{x:?}"), &format!("{y:?}"));
                }
            }
        )*};
    }
    vecs!(tiles, residents, t24, actors, t15, t16, t23, hoods, mixed_a, mixed_b, objects, gangs, trams, trucks, cars,
        report, g_1e4, t7219, slots, players);
    macro_rules! one {
        ($($f:ident),*) => {$(
            if a.$f != b.$f {
                show(stringify!($f), 0, &format!("{:?}", a.$f), &format!("{:?}", b.$f));
            }
        )*};
    }
    one!(t22, t21, t20, train, g_2554);
    out
}
