// SPDX-License-Identifier: GPL-3.0-or-later
//! Synthetic damage view for art_review.py only. No order, simulation tick or write to an existing save.
use formats::save::{self, city::TileBody::*};
use std::{env, fs, io::Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let mut data = save::parse(&fs::read(args.next().unwrap())?)?;
    let mut changed = [0; 2];
    // A small run of neighbouring blocks at a fixed review camera. Force just the
    // ground-floor grid and the refreshed-look bit (0x5C7430), not a live effect.
    for block in &mut data.game.city.blocks {
        for tile in &mut block.tiles {
            let (x, y) = (tile.base.b_4, tile.base.b_5);
            if !(20..35).contains(&x) || !(20..35).contains(&y) {
                continue;
            }
            let building = match &mut tile.body {
                Kind1 { building } | Kind2 { building, .. } | Kind3 { building, .. }
                | Kind4 { building, .. } | Kind5 { building, .. } | Kind6 { building, .. }
                | Kind7 { building, .. } | Kind8 { building, .. } | Kind9 { building, .. }
                | Kind10 { building } => building,
                _ => continue,
            };
            let state = if x < 26 { 1 } else { 2 };
            building.bits_38_a = (building.bits_38_a & !7) | state;
            building.bits_38_c |= 1;
            changed[usize::from(state - 1)] += 1;
        }
    }
    assert!(changed.iter().all(|&n| n > 0), "no damage subjects");
    println!("damaged / burning cells: {changed:?}");
    let bytes = save::write::save_file_owned(data, None)?;
    fs::File::create_new(args.next().unwrap())?.write_all(&bytes)?;
    Ok(())
}
