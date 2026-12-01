# `Graphics/VehicleAndStreetFurnitureSprites*.dat` — vehicles and street objects

Status: **structure verified** — `formats::vehicles` parses both files to the last byte and every sprite index is
in range; the composed first frames look right in `asset-viewer` (street lamps, crates, bins, hydrants, trees,
benches, rail carriages, trams, pickup trucks and cars in all directions). Field meanings marked `TODO(verify)`.

Code: chooser `0x5C1E80` (map object `+0x934`; `0x5C2780` also names the files), loader `0x57FC70`, sub-readers
`0x5A9040` (type) → `0x4C2B60` (animation) → `0x4C2A00` (direction) → `0x4BECF0` (u16 list); parts `0x5A8620` →
`0x5A8770`; sprites `0x57FDC0`; freed by `0x57FAE0`.

| File | Size | Sprites | Picked when |
|------|------|---------|-------------|
| `VehicleAndStreetFurnitureSprites.dat`  | 999 944 | 2071 | ≥ 24 MB RAM |
| `VehicleAndStreetFurnitureSprites2.dat` | 659 815 | 1453 | < 24 MB RAM |

Both have 41 object types.

## Layout (all little-endian)

```
u32 n_sprites
u8  n_types                       41 (read into a dummy; the loader uses the count held in the object)
n_types × Type {                                                  0x5A9040
    u8 n_anims                    1, 2, 3, 4 or 20
    n_anims × Anim {                                              0x4C2B60
        u8 n_dirs                 1, 2, 3, 4, 8 or 16 facing directions
        n_dirs × Dir {                                            0x4C2A00
            u8 n_frames
            n_frames × Frame {
                u8 n; u16 sprite[n]   sprites drawn together, back to front        0x4BECF0
                u8 tag                0, 4, 6 seen; loaded, never read (run 50 h)
            }
        }
    }
    u8 n_parts                    0, 2 or 3
    n_parts × Part {                                              0x5A8620
        u8 kind                   2, 4, 6 seen; loaded, never read
        u8 n_dirs                 16
        n_dirs × PartDir {                                        0x5A8770
            i8 dx, dy             non-zero only every 4th direction (e.g. -13,1 / -1,-13 / 13,-1 / 1,13): door position, sub-tile units (0x615140)
            u8 n; n × { u8 k; u16 sprite[k] }   frames: 8 or 12; 0 in the small file 2
        }
    }
}
n_sprites × Sprite {              0x57FDC0: header as in .spr (i16 w h x y frame_w frame_h, u32 stale offset),
    ...                           then w*h pixels; copied into a new buffer
}
```

Sprite `x`,`y` place each sprite inside its `frame_w`×`frame_h` box (e.g. 186×146 for cars), so a frame is drawn
by blitting its sprites at their offsets in order.

`TODO(verify)`: what the animations of a type are (moving / parked? lights?), the type list (index → car model
or object), (the parts are the doors: `Vehicle_door_pos` / `Vehicle_door_open` / `Vehicle_pick_door` 0x615140..0x615410; 16 directions × 8 frames, kind 6 has 12; the small file 2 keeps the parts but with no frames).
