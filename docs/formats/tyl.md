# `.tyl` tile files (Graphics/Map Graphics)

Status: **verified** — loaders read (`0x5C20B0` map/border/overlay tiles, `0x728080` locations.tyl); all files
render correctly with `game.pal` (`python -I tools/gfx.py tyl …`). Pixels are 8-bit palette indices, row-major,
no compression.

| File | Layout | Loaded as |
|------|--------|-----------|
| `maptiles.tyl` | 80 × 32×32 raw tiles, no header (81 920 bytes) | the game reads only the first **71** (0x47) → slots `+0x52C` of the map view object. City-plan view tiles: ground, streets, rail, river, and the business/building icons. |
| `mediumtiles.tyl` | — | asked for by the code (second argument of 0x5C20B0) but **not shipped**; `TODO(verify)` whether it is ever opened |
| `lowborders.tyl` | u32 count (8), then 8 × 32×32 | slots `+0x764`: territory border pieces for the city plan |
| `medborders.tyl` | u32 count (13), then 13 × 20×20 | slots `+0x784`: border pieces at the medium zoom |
| `EcoOverlay.tyl` | 80 × 32×32, no header | first 71 read into slots `+0x648`; pixels are **transformed while loading** (loop over all 0x400 pixels — `TODO(verify)` the mapping) |
| `mediumroofs.tyl` | 178 × 20×20, no header (71 200 bytes) | rooftop view tiles; loader `TODO(verify)` |
| `locations.tyl` | 3103 records × 1028 bytes: `u8 pixels[32*32]; u16 a; u16 b` | `0x728080`: per record `{ptr pixels; u8 a>>13; u16 a&0x1FFF; u16 b}` (12-byte entries). Pieces of the isometric street view; assembled by `locations.dat` (`TODO`). |

Record count of locations.tyl is computed from the file size: `size / 0x404`.
