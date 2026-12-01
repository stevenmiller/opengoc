# `.spr` — sprite bank

Status: **verified on data** (all 260 `.spr` files, 10 136 sprites; images look correct with `game.pal`).
Loader in the exe: `TODO(verify)` address (strings `Cbitmap::cutnext`, `No more sprite data!` are nearby candidates).

Files: `Graphics/*.spr`, `Graphics/Interface/{640,800}/*.spr` and `.../Faces/*.spr`, `Graphics/Menu/*.spr`,
`Graphics/Menu/Faces/*.spr`.

All values little-endian.

| Offset | Type | Field |
|--------|------|-------|
| 0 | u32 | `count` — number of sprites |
| 4 + 16·i | i16 | `w` — width in pixels |
| +2 | i16 | `h` — height |
| +4 | i16 | `x` — offset of the sprite inside its frame (−1 in some `Buttons.spr` entries, `TODO(verify)` meaning) |
| +6 | i16 | `y` |
| +8 | i16 | `frame_w` — size of the full frame the sprite was cut from (e.g. 64×64 for faces, 3×13 for font glyphs) |
| +10 | i16 | `frame_h` |
| +12 | u32 | `offset` — absolute file offset of the pixel data |

Pixel data: `w*h` bytes, row-major, top row first, no padding, no compression. Each byte is an index into the
256-colour game palette; index 0 is transparent (`TODO(verify)` in the blitter). The data of sprite *i* ends where
sprite *i+1* begins; the first sprite starts right after the table (`4 + 16*count`).

Fonts (`TextFont.spr`, `TooltipFont.spr`) are banks of 256 glyphs indexed by character code.

Faces (`Faces/*.spr`) are layered portrait parts (head, hair, eyes, mouth …) placed at (`x`,`y`) in a 64×64 frame;
`Heads.dat` lists which part files make up a face (see `heads.md`, TODO).

# `game.pal` — palette

Text file in Paint Shop Pro "JASC-PAL" format: line 1 `JASC-PAL`, line 2 `0100`, line 3 count (`256`), then one
`R G B` line (0–255 each) per entry, CRLF line ends. `TODO(verify)`: whether the game reserves/animates any
palette ranges (colour cycling) and whether BMP screens bring their own palette (they contain one).
