# Third-party software and data

The game loads its art and data at runtime from the player's own installation; those files are not included here.

The Rust toolchain, Windows SDK, and C library used for building are not redistributed with this project.

## Multiplayer state comparisons

RustCrypto `sha2` 0.10.9 (MIT OR Apache-2.0) supplies SHA-256 for the build, rules, game data and section digests.
The build uses `syn`, `quote` and `proc-macro2` (all MIT OR Apache-2.0) to derive the field encoders and the matching checkpoint readers. Versions are pinned in `Cargo.lock`.

## Multiplayer encryption

The multiplayer connection (LAN and internet) is encrypted and authenticated with the Noise protocol `NX` pattern,
X25519, ChaCha20-Poly1305 and SHA-256 ([design](docs/multiplayer-design.md#phase-c-internet-play-by-address)). All of
these crates are pure Rust and need no C compiler. They are built into the game program. Their own random source is
not used; the game takes random bytes from the operating system itself.

| Crate | Version | Licence |
|---|---|---|
| `snow` | 0.10.3 | Apache-2.0 OR MIT |
| `curve25519-dalek` | 5.1.0 | BSD-3-Clause |
| `curve25519-dalek-derive` | 0.1.1 | MIT OR Apache-2.0 |
| `subtle` | 2.6.1 | BSD-3-Clause |
| `chacha20poly1305` | 0.11.0 | Apache-2.0 OR MIT |
| `chacha20` | 0.10.2 | MIT OR Apache-2.0 |
| `poly1305` | 0.9.1 | Apache-2.0 OR MIT |
| `universal-hash` | 0.6.1 | MIT OR Apache-2.0 |
| `aead` | 0.6.1 | MIT OR Apache-2.0 |
| `cipher` | 0.5.3 | MIT OR Apache-2.0 |
| `inout` | 0.2.6 | MIT OR Apache-2.0 |
| `crypto-common` | 0.2.2 | MIT OR Apache-2.0 |
| `digest` | 0.11.3 | MIT OR Apache-2.0 |
| `sha2` | 0.11.3 | MIT OR Apache-2.0 |
| `block-buffer` | 0.12.3 | MIT OR Apache-2.0 |
| `hybrid-array` | 0.4.16 | MIT OR Apache-2.0 |
| `cpufeatures` | 0.3.2 | MIT OR Apache-2.0 |
| `cmov` | 0.5.4 | Apache-2.0 OR MIT |
| `ctutils` | 0.4.9 | Apache-2.0 OR MIT |
| `rustc_version`, `semver` (build only) | 0.4.1, 1.0.28 | MIT OR Apache-2.0 |

`typenum` (MIT OR Apache-2.0) was already in the build. The BSD-3-Clause licence of `curve25519-dalek` and `subtle`
asks binary distributions to reproduce its copyright notice and licence text: both are in
`LICENSES/BSD-3-Clause-crypto.txt` (TODO(release): the package scripts' file lists do not include it yet).
`Cargo.lock` also lists optional crates of `snow` (such as `ring`, `p256` and `blake3`) that this build does not
compile; `cargo tree -p game -i ring` prints nothing.

## Sharp text fonts (built into the program)

The **Sharp text** display option draws the game's text with these fonts. They are in `third_party/fonts/` with their
licences, unchanged, and are built into the game program. All four are under the
SIL Open Font License 1.1 (`LICENSES/OFL-1.1-fonts.txt`, also in the release packages). No art pack contains them.
Sources, checksums and settings: [third_party/fonts/ATTRIBUTION.md](third_party/fonts/ATTRIBUTION.md).

- Open Sans, copyright 2020 The Open Sans Project Authors: dialog boxes, windows, lists and tooltips.
- Anton, copyright 2020 The Anton Project Authors: newspaper headline.
- Manufacturing Consent, copyright 2019 The Manufacturing Consent Project Authors: newspaper masthead.
- Barlow Condensed SemiBold, copyright 2017 The Barlow Project Authors: newspaper sub-headline and article.

`skrifa` (MIT OR Apache-2.0) and `ab_glyph_rasterizer` (Apache-2.0) read and draw them on every system.
The menu text uses the system's own Arial (on Linux an installed font of the same widths); it is not shipped.

## Shopfront lettering (optional art build)

[League Gothic](https://github.com/theleagueof/league-gothic), copyright 2010 The League Gothic
Project Authors, [SIL Open Font License 1.1](https://github.com/google/fonts/blob/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/leaguegothic/OFL.txt).
This condensed revival of Alternate Gothic is used for the painted shop boards.
[Build font (TrueType)](https://raw.githubusercontent.com/google/fonts/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/leaguegothic/LeagueGothic%5Bwdth%5D.ttf),
SHA-256 `3b0e998c9a0034222394ffecdd383e6948259ad037b95555b139a217629ce1d0`.
Keep the font outside the repository. Only the rendered pictures go into the pack.

## Lesson slides text (optional art build)

[Courier Prime Regular](https://github.com/quoteunquoteapps/CourierPrime), copyright 2015 The Courier Prime
Project Authors, [SIL Open Font License 1.1](https://github.com/google/fonts/blob/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/courierprime/OFL.txt).
The front end's lesson slides (`tools/ui_art/lessons.py`) set their text in it. The organiser's figures no longer use it.
[Build font (TrueType)](https://raw.githubusercontent.com/google/fonts/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/courierprime/CourierPrime-Regular.ttf),
SHA-256 `72f793376f8e2841656bf21d77a5de010f2929bd6956a22ee848ad0c7eb978af`.
Keep the font outside the repository. Only rendered pictures go into the pack.

## Newspaper lettering (optional art build)

The headline uses one of these two external fonts. Keep the font and licence
together outside the repository. Only the printed picture goes into the pack.

- [Alfa Slab One Regular](https://raw.githubusercontent.com/google/fonts/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/alfaslabone/AlfaSlabOne-Regular.ttf),
  copyright 2016 The Alfa Slab One Project Authors, reserved name "Alfa Slab".
  [SIL Open Font License 1.1](https://github.com/google/fonts/blob/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/alfaslabone/OFL.txt).
  Font SHA-256 `28664afa698a3393bd5a29eec750230a0645c5301d62200e5f2d3a027fb2299d`.
- [Playfair Display variable](https://raw.githubusercontent.com/google/fonts/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/playfairdisplay/PlayfairDisplay%5Bwght%5D.ttf),
  copyright 2017 The Playfair Display Project Authors, reserved name "Playfair Display".
  [SIL Open Font License 1.1](https://github.com/google/fonts/blob/8ffebe29130c319ffde1a8846a65a1ca77f26f53/ofl/playfairdisplay/OFL.txt).
  Font SHA-256 `c40f2293766a503bc70cce9e512ef844a4ccb7cbcde792fe2ea31d191917d8d6`.

## Linux window backend

- `winit` (Apache-2.0): Linux window creation and keyboard/mouse events.
- `softbuffer` (MIT OR Apache-2.0): software frame presentation.
- `minimp3` and `minimp3-sys` (MIT): decode the game's MP3 music on Linux.
- `skrifa` and `ab_glyph_rasterizer` (MIT OR Apache-2.0 / Apache-2.0): draws the menu text on Linux from a font installed on the system; no font is shipped.
- Their transitive Rust dependencies and exact versions are recorded in `Cargo.lock`; their declared licenses are GPL-3.0-compatible.
- WSLg/X11 systems need the `libxkbcommon-x11` runtime library; it is a system dependency and is not linked statically or redistributed.
