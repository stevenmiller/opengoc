// SPDX-License-Identifier: GPL-3.0-or-later
//! Street names of a Fan large city (run 82 c, docs/fan_large_city_step5.md). The original's new-game code
//! (`0x654AD0`) picks `blocks_w + 1` vertical names from `Data\Street.ver` and `blocks_h + 1` horizontal ones from
//! `Data\Street.hor` (chunk 13); [`assign`] is that pick (`0x6548A0`, the game's `rand()`), [`extend`] the Fan
//! large city's fill for the streets past the template's own (a local xorshift, no game draws).

use formats::save::misc::StreetNames;

use crate::map_size::MapSize;

/// The names of one pool file (one per line, blank lines and surrounding spaces dropped).
pub fn parse_pool(text: &[u8]) -> Vec<Vec<u8>> {
    text.split(|&c| c == b'\n')
        .map(|l| l.trim_ascii().to_vec())
        .filter(|l| !l.is_empty())
        .collect()
}

/// The name pools of the two files (`Data\Street.ver`, `Data\Street.hor`; one name per line).
pub type Pools = (Vec<Vec<u8>>, Vec<Vec<u8>>);

/// The original's new-game street names: `0x6548A0` picks `blocks_w + 1` line numbers in `0..ver.len()` and
/// `blocks_h + 1` in `0..hor.len()` with the game's `rand()`, each number once (a repeat draws again; the first
/// street takes its draw as it comes), sorts the `(line, street)` pairs by line and takes the street's name from
/// that line of the file. `0x654AD0` runs it for the vertical streets and then for the horizontal ones, so the whole
/// call draws `blocks_w + 1 + blocks_h + 1` values plus one per repeat. Returns the number of draws.
///
/// The names replace the template's (`StreetNames` holds `blocks_w + 1` + `blocks_h + 1` entries; the form is the
/// length-prefixed bytes of the file line, no NUL).
pub fn assign(names: &mut StreetNames, blocks: (u32, u32), rng: &mut crate::rng::GameRng, pool: &Pools) {
    let (bw, bh) = blocks;
    let vertical = pick(bw as usize + 1, pool.0.len(), rng, &pool.0);
    let horizontal = pick(bh as usize + 1, pool.1.len(), rng, &pool.1);
    if !vertical.is_empty() {
        names.vertical = vertical;
    }
    if !horizontal.is_empty() {
        names.horizontal = horizontal;
    }
}

/// `StreetNames_assign` 0x654AD0's tail after each picker call: for each of the four tram avenues the street's name
/// is copied to the **next** street. `FUN_00654ad0` runs a 4-iteration loop over `game + 0x320 + 0x44 i` (the column
/// avenues, right after the vertical picker wrote `game + 0x156c`) and one over `game + 0x430 + 0x44 i` (the rows,
/// after the horizontal one wrote `game + 0x14e8`); each iteration frees the *next* street's name and stores a copy of
/// the avenue's own. Emulated seed 1: the columns 7 / 13 / 28 / 35 make streets 8 / 14 / 29 / 36 repeat the name
/// before them and the rows 4 / 10 / 23 / 27 make 5 / 11 / 24 / 28 do the same - the picker's own name for those
/// streets is thrown away.
pub fn copy_avenue_names(names: &mut StreetNames, avenues: &[[u32; 2]]) {
    for &[col, row] in avenues {
        let (c, r) = (col as usize, row as usize);
        if let Some(v) = names.vertical.get(c).cloned() {
            if let Some(t) = names.vertical.get_mut(c + 1) {
                *t = v;
            }
        }
        if let Some(h) = names.horizontal.get(r).cloned() {
            if let Some(t) = names.horizontal.get_mut(r + 1) {
                *t = h;
            }
        }
    }
}

/// One pass of `0x6548A0`: `want` street names out of `pool` (`count` lines), the `(line, street)` pairs sorted by
/// line. Empty when the pool or the want count is empty (nothing is drawn then, as the original's loop does not run).
fn pick(want: usize, count: usize, rng: &mut crate::rng::GameRng, pool: &[Vec<u8>]) -> Vec<Vec<u8>> {
    if want == 0 || count == 0 || pool.is_empty() {
        return Vec::new();
    }
    let count = count as i32;
    let mut picks: Vec<(i32, usize)> = Vec::with_capacity(want);
    for street in 0..want {
        let mut line = rng.below(count);
        while picks.iter().any(|p| p.0 == line) {
            line = rng.below(count);
        }
        picks.push((line, street));
    }
    picks.sort_by_key(|p| p.0);
    let mut out = vec![Vec::new(); want];
    for (line, street) in picks {
        out[street] = pool.get(line as usize).cloned().unwrap_or_default();
    }
    out
}

/// Grows `names` to `size.blocks_w + 1` vertical and `size.blocks_h + 1` horizontal names: the existing ones stay,
/// the new ones come from `pool` (vertical, horizontal) in a seed-dependent order, each name at most once on the
/// map (a pool that runs out repeats). A saved name's form (a trailing NUL or not) follows the template's first name.
pub fn extend(names: &mut StreetNames, size: MapSize, pool: &(Vec<Vec<u8>>, Vec<Vec<u8>>), seed: u32) {
    grow(&mut names.vertical, size.blocks_w as usize + 1, &pool.0, seed);
    grow(&mut names.horizontal, size.blocks_h as usize + 1, &pool.1, seed.rotate_left(16));
}

fn bare(n: &[u8]) -> &[u8] {
    n.split(|&c| c == 0).next().unwrap_or(&[])
}

fn grow(list: &mut Vec<Vec<u8>>, want: usize, pool: &[Vec<u8>], seed: u32) {
    if list.len() >= want {
        list.truncate(want);
        return;
    }
    let nul = list.first().is_some_and(|n| n.last() == Some(&0));
    let form = |n: &[u8]| {
        let mut v = n.to_vec();
        if nul {
            v.push(0);
        }
        v
    };
    let used: std::collections::HashSet<Vec<u8>> = list.iter().map(|n| bare(n).to_vec()).collect();
    let mut fresh: Vec<&Vec<u8>> = pool.iter().filter(|n| !used.contains(n.as_slice())).collect();
    // dropped duplicates of the pool itself, then a shuffle by a local xorshift of the seed (not the game's rand)
    let mut seen = std::collections::HashSet::new();
    fresh.retain(|n| seen.insert(n.as_slice()));
    let mut x = seed | 1;
    for i in (1..fresh.len()).rev() {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        fresh.swap(i, x as usize % (i + 1));
    }
    let template: Vec<Vec<u8>> = list.clone();
    let mut k = 0usize;
    while list.len() < want {
        if fresh.is_empty() {
            if template.is_empty() {
                list.push(Vec::new());
            } else {
                list.push(template[k % template.len()].clone());
            }
        } else {
            let n = fresh[k % fresh.len()];
            list.push(form(n));
        }
        k += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pick of `0x6548A0`: the draws are `rand() % count` in street order, a repeat draws again; the names come
    /// from the lines in ascending order (the sorted `(line, street)` pairs).
    #[test]
    fn assign_picks_lines_with_the_game_rand() {
        use crate::rng::GameRng;
        let pool = ((0..8).map(|i| format!("V{i} AVE").into_bytes()).collect::<Vec<_>>(), (0..5).map(|i| format!("H{i} ST").into_bytes()).collect::<Vec<_>>());
        let mut names = StreetNames { vertical: Vec::new(), horizontal: Vec::new() };
        let mut rng = GameRng::new(1);
        let mut expect = GameRng::new(1);
        // what the original does: 4 vertical (3 streets) then 3 horizontal (2 streets), a repeat drawing again
        let mut v = Vec::new();
        while v.len() < 3 {
            let line = expect.below(8);
            if !v.contains(&line) {
                v.push(line);
            }
        }
        let mut h = Vec::new();
        while h.len() < 2 {
            let line = expect.below(5);
            if !h.contains(&line) {
                h.push(line);
            }
        }
        assign(&mut names, (2, 1), &mut rng, &pool);
        assert_eq!(names.vertical.len(), 3);
        assert_eq!(names.horizontal.len(), 2);
        let mut v2 = v.clone();
        v2.sort();
        for (street, line) in v2.iter().enumerate() {
            assert_eq!(names.vertical[street], pool.0[*line as usize], "vertical street {street} = line {line}");
        }
        let mut h2 = h.clone();
        h2.sort();
        for (street, line) in h2.iter().enumerate() {
            assert_eq!(names.horizontal[street], pool.1[*line as usize], "horizontal street {street} = line {line}");
        }
        assert_eq!(rng.seed, expect.seed, "the same draws (repeats included)");
    }

    /// Without a pool nothing is drawn and the template's names stay.
    #[test]
    fn assign_without_a_pool_draws_nothing() {
        use crate::rng::GameRng;
        let mut names = StreetNames { vertical: vec![b"A AVE".to_vec()], horizontal: vec![b"X ST".to_vec()] };
        let mut rng = GameRng::new(7);
        assign(&mut names, (40, 32), &mut rng, &(Vec::new(), Vec::new()));
        assert_eq!(rng.seed, GameRng::new(7).seed);
        assert_eq!(names.vertical, vec![b"A AVE".to_vec()]);
        assert_eq!(names.horizontal, vec![b"X ST".to_vec()]);
    }

    #[test]
    fn grows_without_repeats() {
        let mut names = StreetNames { vertical: vec![b"A AVE\0".to_vec(), b"B AVE\0".to_vec()], horizontal: vec![b"X ST\0".to_vec()] };
        let pool = (
            (0..200).map(|i| format!("V{i} AVE").into_bytes()).chain([b"A AVE".to_vec()]).collect::<Vec<_>>(),
            parse_pool(b"P ST\r\nQ ST\r\n\r\nX ST\r\n"),
        );
        extend(&mut names, MapSize::new(80, 3), &pool, 5);
        assert_eq!(names.vertical.len(), 81);
        assert_eq!(names.horizontal.len(), 4);
        assert!(names.vertical.iter().all(|n| n.last() == Some(&0)));
        let set: std::collections::HashSet<_> = names.vertical.iter().collect();
        assert_eq!(set.len(), 81);
        // the pool's names other than the map's own, then repeats
        assert_eq!(names.horizontal[0], b"X ST\0");
        assert!(names.horizontal[1..].iter().all(|n| n == b"P ST\0" || n == b"Q ST\0"));
    }
}
