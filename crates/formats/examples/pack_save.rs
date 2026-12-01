// SPDX-License-Identifier: GPL-3.0-or-later
// Packs an unpacked save container (`Game_save`'s chunk writes, as `tools/newgame_emu.ps1` and the week oracle write
// them) into the game's own save file form, so the oracle tools that read a save from `Saved Games` can use it.
//   cargo run --release -q -p formats --example pack_save -- <unpacked .bin> <packed save>
// Writes nothing into the game install: the output path is the caller's.
use std::path::PathBuf;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() != 2 {
        eprintln!("usage: pack_save <unpacked .bin> <packed save>");
        std::process::exit(2);
    }
    let data = std::fs::read(&a[0]).unwrap_or_else(|e| {
        eprintln!("{}: {e}", a[0]);
        std::process::exit(1);
    });
    let chunks = formats::chunks::parse(&data).unwrap_or_else(|e| {
        eprintln!("{}: not an unpacked container: {e}", a[0]);
        std::process::exit(1);
    });
    let packed = formats::save::write::write_packed(&chunks).unwrap_or_else(|e| {
        eprintln!("pack: {e}");
        std::process::exit(1);
    });
    let out = PathBuf::from(&a[1]);
    std::fs::write(&out, &packed).unwrap_or_else(|e| {
        eprintln!("{}: {e}", out.display());
        std::process::exit(1);
    });
    println!("{}: {} chunks, {} bytes -> {} bytes", out.display(), chunks.len(), data.len(), packed.len());
}
