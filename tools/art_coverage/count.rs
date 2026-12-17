// SPDX-License-Identifier: GPL-3.0-or-later
// Counts which nonzero normal-grid street cells the Blender art covers, per map.
// Build and run: see docs/status/art-coverage.md. Reads only a private copy of the install.
//   count.exe <ids-file> <label=save-path>...
// <ids-file> lists the covered piece ids, one per line (art_coverage.py makes it).
// Output, tab separated: `map label ground_missing ground_covered building_missing building_covered`
// then `miss label kind base missing_cells` for every base with missing cells (kind g = ground, b = building).
use std::{collections::HashSet, env, fs, path::PathBuf};
fn main() {
    let dir = PathBuf::from(env::var_os("OPENGOC_GAME_DIR").unwrap());
    let loc = formats::locations::parse_locations(&fs::read(dir.join("Graphics/Map Graphics/locations.dat")).unwrap()).unwrap();
    let args: Vec<String> = env::args().skip(1).collect();
    let ids: HashSet<u32> = fs::read_to_string(&args[0]).unwrap().lines().filter_map(|s| s.trim().parse().ok()).collect();
    for spec in &args[1..] {
        let (label, path) = spec.split_once('=').unwrap();
        let save = formats::save::parse(&fs::read(path).unwrap()).unwrap();
        let mut totals = [[0u64; 2]; 2]; // [ground, building] x [missing, covered]
        let mut missing = vec![[0u64; 2]; loc.locations.len()];
        for t in save.game.city.blocks.iter().flat_map(|b| b.tiles.iter().take(25)) {
            if t.kind > 10 { continue; }
            let k = (t.kind != 0) as usize;
            let stack = &t.base.path_words;
            for &id in stack {
                for &p in loc.locations[id as usize].grids[0].cells.iter().flatten() {
                    if p == 0 { continue; }
                    let hit = ids.contains(&p);
                    totals[k][hit as usize] += 1;
                    if !hit { missing[stack[0] as usize][k] += 1; }
                }
            }
        }
        println!("map\t{label}\t{}\t{}\t{}\t{}", totals[0][0], totals[0][1], totals[1][0], totals[1][1]);
        for (id, n) in missing.iter().enumerate() {
            if n[0] > 0 { println!("miss\t{label}\tg\t{id}\t{}", n[0]); }
            if n[1] > 0 { println!("miss\t{label}\tb\t{id}\t{}", n[1]); }
        }
    }
}
