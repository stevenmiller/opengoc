# Third-party software and data

The game loads its art and data at runtime from the player's own installation; those files are not included here.

The Rust toolchain, Windows SDK, and C library used for building are not redistributed with this project.

## Linux window backend

- `winit` (Apache-2.0): Linux window creation and keyboard/mouse events.
- `softbuffer` (MIT OR Apache-2.0): software frame presentation.
- `minimp3` and `minimp3-sys` (MIT): decode the game's MP3 music on Linux.
- `skrifa` and `ab_glyph_rasterizer` (MIT OR Apache-2.0 / Apache-2.0): draws the menu text on Linux from a font installed on the system; no font is shipped.
- Their transitive Rust dependencies and exact versions are recorded in `Cargo.lock`; their declared licenses are GPL-3.0-compatible.
- WSLg/X11 systems need the `libxkbcommon-x11` runtime library; it is a system dependency and is not linked statically or redistributed.
