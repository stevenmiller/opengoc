# `Graphics/PeopleSprites*.dat` — people on the city map

Status: **structure verified** — `formats::people` parses all four files to the last byte; composed frames look right
in `asset-viewer` (a man in a suit turning through 8 directions, a reporter with hat, coat and newspaper). Layer
lookup `layer_bases[layer][variant] + frame` is verified by the pictures and by the bases ending exactly at the
sprite count. The loader was also run in the p-code emulator with the object's two counts forced to the stored values
(`an analysis script 71f0b0 <game> <out.tsv> 1000 "s:graphics\PeopleSprites.dat" J71f247:71f24b:ESI~660
J71f292:71f296:EAX~660 J71f2e6:71f2ed:ESI~6 J71f343:71f34a:EAX~6`): it reads the whole file to the last byte, with one
skip per sprite (21 880). Without the forced counts it reads both counts as 0 and gets lost.
Field meanings marked `TODO(verify)` are guesses from the data.

Code: chooser `0x5C1E80` (map object `+0x838`), loader `0x71F0B0`, sub-readers `0x5E4470` (look), `0x542C30` →
`0x58D2E0` → `0x58D150` → `0x48A880` (animations), `0x71F4C0` (sprites); freed by `0x71EDA0`.

## Which file

| File | Size | Sprites | Picked when (`0x5C1E80`) |
|------|------|---------|------------------|
| `PeopleSprites.dat`  | 3 704 328 | 21 880 | flag `map+0x24E5` = 0 and ≥ 24 MB RAM |
| `PeopleSprites3.dat` | 3 105 127 | 19 226 | flag = 0 and < 24 MB RAM |
| `PeopleSprites2.dat` | 3 700 265 | 21 880 | flag ≠ 0 and ≥ 24 MB RAM |
| `PeopleSprites4.dat` | 3 103 185 | 19 226 | flag ≠ 0 and < 24 MB RAM |

`TODO(verify)`: the flag at `map+0x24E5` is probably the "hats" option (files 2/4 have a slightly smaller
animation table). The small variants (3/4) drop sprites, not looks or animations.

Before the file, the loader reads `Graphics/shadow.spr` (an ordinary one-sprite `.spr`, 29×16 at 53,60 in a 128×96
frame), the shadow drawn under every person.

## Layout (all little-endian)

```
u16  n_looks                        1632   (read into a dummy; the loader uses the count held in the object,
                                            which must be equal)
n_looks × Look {                     0x5E4470
    u8 variant[25]                  per layer: which variant of that layer, 255 = layer not drawn
}
u16  n_groups                       6      (same dummy/object-count arrangement)
n_groups × LookGroup {
    u32 n;  u16 looks[n]            108, 108, 108, 27, 27, 27 looks (0-107, 108-215, …, 378-404)
    u32 m;  u16 extra[m]            1 entry (405, 406, 407) for groups 0-2, none for 3-5   TODO(verify)
}
u8   n_anims                        101                                   0x542C30
n_anims × Anim {                                                          0x58D2E0
    u8 n_dirs                       8 (facing directions)
    n_dirs × Dir {                                                        0x58D150
        u8 n_frames
        n_frames × Frame {                                                0x48A880
            u8  n
            u16 frame[n]            frame number inside the layer
            u8  layer[n]            layer index (0-24), in drawing order (back to front)
            u8  tag                 signed walking step (0 or 2 seen), dir +0xC; read by the walk / die goals (0x5D2B67)
        }
    }
}
u32  n_sprites                                                           0x71F4C0
n_sprites × Sprite {
    i16 w, h, x, y, frame_w, frame_h   as in .spr; frame 128×96
    u32 offset                         stale (offset in the source bank); ignored by the loader
    u8  pixels[w*h]                    palette indices, 0 = transparent
}
25 × { u8 n; u32 base[n] }             first sprite of each variant of each layer
```

The loader does not copy the pixels one by one: it takes the current buffer pointer (`0x7018E0`) and skips
`w*h` bytes through TextFile vtable slot `+0x20` = `0x701880` (the same function writes use to grow the buffer).

## Drawing a person

For look `L`, animation `a`, direction `d`, frame `f`: for each `(frame, layer)` of `anims[a].dirs[d][f]` in order,
skip the layer if `looks[L][layer] == 255`, else draw sprite `base[layer][looks[L][layer]] + frame` at its
`x`,`y` inside the 128×96 box (`PeopleSprites::compose`).

Variants of one layer have different sizes (layer 0: 448, 448, 448, 444, 356, 444 sprites), so not every
animation exists for every variant: e.g. layer 2 has 452 sprites but animations 75-80 use frames 452-479. Looks
using such variants presumably never play those animations `TODO(verify)`. Layers 1/2/3/9 and 0/8 share frame
numbering; layer 24 (8 sprites) is only used by animations 55, 97, 98.

`TODO(verify)`: which animation index is walk / stand / shoot / die …, what each layer is (body, legs, head, hat,
weapon …), and how a person's look is chosen from the groups.
