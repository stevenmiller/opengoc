// SPDX-License-Identifier: GPL-3.0-or-later
//! Writes the unpacked container of a save / scenario file (the bytes the original's chunk reader sees, as
//! `tools/ghidra_scripts/EmuLoadV2.java` / `EmuLoadDraws.java` take them) and lists its chunk ids and sizes.
//!   cargo run -p formats --example unpack_save -- <save file> <out .bin>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 3 {
        eprintln!("usage: unpack_save <save file> <out .bin>");
        std::process::exit(2);
    }
    let file = std::fs::read(&a[1]).expect("read the save");
    let d = formats::pack::unpack(&file).expect("unpack");
    std::fs::write(&a[2], &d).expect("write the .bin");
    for c in formats::chunks::parse(&d).expect("chunks") {
        println!("chunk {:#04x} {} bytes", c.id, c.data.len());
    }
}
