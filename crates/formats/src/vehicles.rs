// SPDX-License-Identifier: GPL-3.0-or-later
//! `Graphics/VehicleAndStreetFurnitureSprites*.dat` — cars, trucks and street objects (docs/formats/vehicles.md).

use crate::cur::Cur;
use crate::spr::Sprite;
use crate::Result;

/// One drawn frame: sprites drawn together, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub sprites: Vec<u16>,
    /// Byte stored after the sprite list (0, 4, 6 seen): loaded into the direction's `+8` byte array by
    /// `VehicleAnimDir_read` 0x4C2A00 and never read. None of the 23 functions that load the sprite table
    /// (game `+0x940`, InsnGrep run 50 h: draw `StreetDraw_object` 0x5C8F80, `Vehicle_tick`, trains, birds,
    /// projectiles, door code) touch a direction's `+8`; they use only `+0` (frame count) and `+4` (frames).
    pub tag: u8,
}

/// An animation: one frame list per facing direction (1, 2, 3, 4, 8 or 16 directions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anim {
    pub dirs: Vec<Vec<Frame>>,
}

/// One direction of a [`Part`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartDir {
    /// The door's position relative to the vehicle for this facing (vehicle `+0xE`), in sub-tile units: added to
    /// the vehicle's sub-tile x / y (`Vehicle_door_pos` 0x615140, then `Pos_carry`); `Vehicle_pick_door` 0x615410
    /// picks the door on the person's side by their signs. Non-zero only every fourth direction in the files.
    pub dx: i8,
    pub dy: i8,
    /// Frames, each a list of sprite indices.
    pub frames: Vec<Vec<u16>>,
}

/// A door of a vehicle (`Vehicle_door_pos` 0x615140, `Vehicle_door_open` 0x615360, `Vehicle_pick_door`
/// 0x615410): the vehicle keeps one animation step per part (`+0x1C` bytes, 0xFF = closed, count `+0x18` = the
/// type's part count, `Vehicle_place_at`); the door is open at the last frame; `StreetDraw_object` draws the
/// frames of the current step for the vehicle's facing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// First byte of the record (2, 4, 6 seen): stored at part `+0` by `VehiclePart_read` 0x5A8620 and never read
    /// (the door code and the draw use only `+1` direction count and `+4` directions; same 23-function scan as
    /// [`Frame::tag`]).
    pub kind: u8,
    pub dirs: Vec<PartDir>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectType {
    pub anims: Vec<Anim>,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VehicleSprites {
    pub types: Vec<ObjectType>,
    pub sprites: Vec<Sprite>,
}

fn u16_list(c: &mut Cur) -> Result<Vec<u16>> {
    // 0x4BECF0: u8 n; n × u16
    let n = c.u8()? as usize;
    c.u16s(n)
}

/// Parses a whole file (loader 0x57FC70).
pub fn parse(data: &[u8]) -> Result<VehicleSprites> {
    let mut c = Cur::new(data, "VehicleAndStreetFurnitureSprites");
    let n_sprites = c.count32()?;
    let n_types = c.u8()?; // the loader reads it into a dummy and uses the count held in the object
    let mut types = Vec::with_capacity(n_types as usize);
    for _ in 0..n_types {
        // 0x5A9040
        let n_anims = c.u8()?;
        let mut anims = Vec::with_capacity(n_anims as usize);
        for _ in 0..n_anims {
            // 0x4C2B60
            let n_dirs = c.u8()?;
            let mut dirs = Vec::with_capacity(n_dirs as usize);
            for _ in 0..n_dirs {
                // 0x4C2A00
                let n_frames = c.u8()?;
                let mut frames = Vec::with_capacity(n_frames as usize);
                for _ in 0..n_frames {
                    let sprites = u16_list(&mut c)?;
                    let tag = c.u8()?;
                    frames.push(Frame { sprites, tag });
                }
                dirs.push(frames);
            }
            anims.push(Anim { dirs });
        }
        let n_parts = c.u8()?;
        let mut parts = Vec::with_capacity(n_parts as usize);
        for _ in 0..n_parts {
            // 0x5A8620
            let kind = c.u8()?;
            let n_dirs = c.u8()?;
            let mut dirs = Vec::with_capacity(n_dirs as usize);
            for _ in 0..n_dirs {
                // 0x5A8770
                let (dx, dy) = (c.u8()? as i8, c.u8()? as i8);
                let n = c.u8()?;
                let frames = (0..n).map(|_| u16_list(&mut c)).collect::<Result<_>>()?;
                dirs.push(PartDir { dx, dy, frames });
            }
            parts.push(Part { kind, dirs });
        }
        types.push(ObjectType { anims, parts });
    }
    // 0x57FDC0: the sprites (count from the first u32), each header + pixels.
    let sprites = c.inline_sprites(n_sprites)?;
    c.done()?;
    Ok(VehicleSprites { types, sprites })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_truncated() {
        assert!(parse(&[1, 0, 0, 0, 1]).is_err());
    }

    /// Both shipped files parse to the last byte and every sprite reference is in range.
    #[test]
    fn all_vehicle_files() {
        let Some(g) = crate::test_game_dir() else { return };
        for (name, n_sprites) in [("VehicleAndStreetFurnitureSprites", 2071), ("VehicleAndStreetFurnitureSprites2", 1453)] {
            let v = parse(&g.read(&format!("Graphics/{name}.dat")).unwrap()).unwrap();
            assert_eq!((v.types.len(), v.sprites.len()), (41, n_sprites), "{name}");
            let n = v.sprites.len() as u16;
            for t in &v.types {
                for f in t.anims.iter().flat_map(|a| a.dirs.iter().flatten()) {
                    assert!(f.sprites.iter().all(|&s| s < n), "{name}");
                }
                for d in t.parts.iter().flat_map(|p| &p.dirs) {
                    assert!(d.frames.iter().flatten().all(|&s| s < n), "{name}");
                }
            }
        }
    }
}
