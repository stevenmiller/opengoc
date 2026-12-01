# Smaller data files

## `Data/Hall Of Fame.dat`
Status: layout from the loader `0x634B20` (reads records of `0x68` bytes until the file ends); fields partly
`TODO(verify)` against the Hall of Fame screen.

1144 bytes = 11 records × 104 (0x68):

| Offset | Type | Field |
|--------|------|-------|
| 0x00 | u32 | value 1 (80, 72, 70 … in the shipped top entries: probably the score / power %) |
| 0x04 | u32 | value 2 |
| 0x08 | u32 | value 3 |
| 0x0C | u32 | money |
| 0x10 | u32 | value 5 |
| 0x14 | char[14] | first name |
| 0x22 | char[14] | surname |
| 0x30 | char[14] | nickname |
| 0x3E | 42 bytes | `TODO(verify)` — probably the portrait description (face parts from `Heads.dat`) |

The game rewrites this file when a game ends (writer `TODO`), so the user's copy contains their own entries.

## `Data/Names/Names.dat`
See `formats::names`: packed (Huffman + RLE), then `u32 groups (15)`; each group three lists (male first names,
female first names, surnames — `TODO(verify)`), then the nickname list. `list = u32 n; n × char[32]`.

## `Data/Log.dat`
10 000 bytes = 5000 × u16, a rising curve starting at 0xD8F0. Read raw into the sound object at startup
(`0x6A57B0`, `+0x6C`); presumably a logarithmic volume table `TODO(verify)`.

## `Data/Street.hor`, `Data/Street.ver`
Plain text, one street name per line (CRLF): names for the horizontal and vertical streets of the city.
Loaded together with the economics tables (`0x654AD0`).

## `Graphics/Interface/*/Heads.dat`, `Hatless Heads.dat`, `Graphics/Menu/Heads.dat`
Portrait composition tables. Status: **structure verified** — `formats::heads` parses all five files to the last
byte (the loader was also emulated with EmuCall, `the decoded output`, and consumed the whole 640 file);
all named `.spr` files exist in the `Faces/` folder next to the `.dat` (except `none.spr`, `lucky.spr`,
`charles.spr` under `Graphics/Menu/Faces`). Meanings are guesses, `TODO(verify)` until the portrait renderer is
decompiled. Callers: `0x5FDF90` (`%sHeads.dat` / `%sHatless Heads.dat` for the screen resolution), `0x634B20`
(menu), `0x72BA90`. Face size: 64×64 at 640×480, 80×80 otherwise.

```
— clothes (0x713950) —
u32 n; n × { u32 len; char name[len] }        21 clothes files: smart.spr, smar.spr, cop.spr … none.spr
u32 n; n × Clothes {                          one per clothes file (0x713360 reads two layers)
    2 × Layer {
        u32 slots; u32 len[slots]
        slots × u32 sprite[len[i]]            sprite indices in the clothes file
        slots × u32 file[len[i]]              clothes-file index for each sprite (= the set itself in the data)
    }                                         layer 0 uses the upper half of the file's sprites, layer 1 the
}                                             lower half — TODO(verify): front/back of the head
u32 n; n × Group {                            11 groups (0x713700)
    u32 k; k × { u32 m; u32 clothes[m] }      11 slot lists of clothes-file indices; group 10 = all none.spr
}
— parts (0x712FA0, 16-byte objects) —
u32 n; n × { u32 a; u32 x[a]; u32 b; u32 y[b] }   14: indices into a face file (e.g. 0,1,2 / 33,34) — TODO(verify)
                                                  eyes / mouth animation frames
— faces (0x7130B0, 24-byte objects) —
u32 n; n × Face {                             62 (Hatless: fewer bytes, same layout)
    u32 len; char file[len]                   face .spr: aam1.SPR, cm1.SPR … lucky.spr, charles.spr
    u32 group                                 0-10, index into the groups (10 = named characters)
    u32 k                                     6
    u32 sprite[k]                             17,0,11,5,1,13 in every face  — indices into the face file
    u32 kind[k]                               1,1,2,6,4,4 in every face     — TODO(verify)
    u16 style                                 0-5                           — TODO(verify)
}
```
Face file names: `a`/`aa`/`c`/`g`/`h`/`ir`/`it`/`j`/`p` + `m`/`f` + number — presumably ethnicity (American,
African-American, Chinese, German, Hispanic, Irish, Italian, Jewish, Polish) and sex `TODO(verify)`.
The groups fit that reading: `Face.group` is 0-8 for the male faces (one group per name prefix), 9 for all
female faces, 10 for lucky/charles; slot 8 of each group lists clergy clothes that differ per group (vicar.spr,
hc.spr, r.spr, orth.spr, bud.spr), so a slot is probably a profession and the group an ethnic group `TODO(verify)`.
