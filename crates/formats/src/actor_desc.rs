// SPDX-License-Identifier: GPL-3.0-or-later
//! Picture-independent people and vehicle descriptions. The text representation is JSON.

use serde::{Deserialize, Serialize};
use crate::{people, vehicles, vehscript, Error, Result};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorDescription {
    pub looks: Vec<[u8; people::LAYERS]>,
    pub look_groups: Vec<LookGroup>,
    pub anims: Vec<PeopleAnim>,
    pub layer_bases: Vec<Vec<u32>>,
    pub vehicles: VehicleDescription,
    pub scripts: Vec<Vec<ScriptStep>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookGroup { pub looks: Vec<u16>, pub extra: Vec<u16> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeopleAnim { pub dirs: Vec<Vec<PeopleFrame>> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeopleFrame { pub layers: Vec<(u16, u8)>, pub tag: u8 }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehicleDescription { pub types: Vec<VehicleType> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehicleType { pub anims: Vec<VehicleAnim>, pub parts: Vec<VehiclePart> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehicleAnim { pub dirs: Vec<Vec<VehicleFrame>> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehicleFrame { pub sprites: Vec<u16> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehiclePart { pub dirs: Vec<VehiclePartDir> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VehiclePartDir { pub dx: i8, pub dy: i8, pub frames: Vec<Vec<u16>> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptStep { pub a: u8, pub b: u16, pub items: Vec<(u8, u8, u16)> }

impl ActorDescription {
    pub fn from_install(p: &people::PeopleSprites, v: &vehicles::VehicleSprites, scripts: &[vehscript::Script]) -> Self {
        Self {
            looks: p.looks.clone(),
            look_groups: LookGroup::from_install(&p.look_groups),
            anims: PeopleAnim::from_install(&p.anims),
            layer_bases: p.layer_bases.clone(),
            vehicles: VehicleDescription::from_install(v),
            scripts: ScriptStep::from_install(scripts),
        }
    }
    /// Assemble the existing renderer container from description metadata and an independent sprite bank.
    pub fn people_sprites(&self, sprites: Vec<crate::spr::Sprite>) -> people::PeopleSprites {
        people::PeopleSprites {
            looks: self.looks.clone(),
            look_groups: self.look_groups.iter().map(|g| people::LookGroup { looks: g.looks.clone(), extra: g.extra.clone() }).collect(),
            anims: self.anims.iter().map(|a| people::Anim { dirs: a.dirs.iter().map(|d| d.iter().map(|f| people::Frame { layers: f.layers.clone(), tag: f.tag }).collect()).collect() }).collect(),
            layer_bases: self.layer_bases.clone(), sprites,
        }
    }
    pub fn sprite_index(&self, look: usize, layer: u8, frame: u16, sprite_count: usize) -> Option<usize> {
        let variant = *self.looks.get(look)?.get(usize::from(layer))?;
        let base = *self.layer_bases.get(usize::from(layer))?.get(usize::from(variant))?;
        let index = base as usize + usize::from(frame);
        (index < sprite_count).then_some(index)
    }
    pub fn parse(text: &str) -> Result<Self> {
        let value: serde_json::Value = serde_json::from_str(text)
            .map_err(|e| Error::Invalid(format!("actor description: {e}")))?;
        if value.get("generated").and_then(serde_json::Value::as_str) == Some("procedural-v1") {
            return Ok(Self::generated_procedural_v1());
        }
        serde_json::from_value(value).map_err(|e| Error::Invalid(format!("actor description: {e}")))
    }
    fn generated_procedural_v1() -> Self {
        const DIRECTIONS: usize = 8;
        const FRAMES: usize = 4;
        const LOOK_VARIANTS: usize = 4;
        const LOOK_COUNT: usize = 65_536;
        const LOOK_GROUPS: usize = 8;
        const LOOK_GROUP_MEMBERS: usize = 256;
        const PEOPLE_ANIMS: usize = 256;
        const VEHICLE_DIRECTIONS: usize = 16;
        const VEHICLE_FRAMES: usize = 8;
        const VEHICLE_ANIMS: usize = 256;
        const VEHICLE_TYPES: usize = 64;
        let looks = (0..LOOK_COUNT).map(|i| {
            let mut layers = [u8::MAX; people::LAYERS];
            layers[0] = (i % LOOK_VARIANTS) as u8;
            layers
        }).collect();
        let look_groups = (0..LOOK_GROUPS).map(|i| LookGroup {
            looks: (i..LOOK_GROUP_MEMBERS).step_by(LOOK_GROUPS).map(|n| n as u16).collect(),
            extra: vec![i as u16],
        }).collect();
        let people_dirs: Vec<Vec<PeopleFrame>> = (0..DIRECTIONS).map(|d| (0..FRAMES).map(|f| PeopleFrame {
            layers: vec![((d * FRAMES + f) as u16, 0)], tag: 2,
        }).collect()).collect();
        let anims = (0..PEOPLE_ANIMS).map(|_| PeopleAnim { dirs: people_dirs.clone() }).collect();
        let layer_bases = vec![(0..LOOK_VARIANTS).map(|i| (i * DIRECTIONS * FRAMES) as u32).collect()];
        let types = (0..VEHICLE_TYPES).map(|kind| {
            let dirs: Vec<Vec<VehicleFrame>> = (0..VEHICLE_DIRECTIONS).map(|d| (0..VEHICLE_FRAMES).map(|_| VehicleFrame {
                sprites: vec![(kind * VEHICLE_DIRECTIONS + d) as u16],
            }).collect()).collect();
            VehicleType {
                anims: (0..VEHICLE_ANIMS).map(|_| VehicleAnim { dirs: dirs.clone() }).collect(),
                parts: Vec::new(),
            }
        }).collect();
        Self { looks, look_groups, anims, layer_bases, vehicles: VehicleDescription { types }, scripts: Vec::new() }
    }
    pub fn write(&self) -> Result<String> {
        serde_json::to_string_pretty(self).map_err(|e| Error::Invalid(format!("actor description: {e}")))
    }
}
impl LookGroup {
    pub fn from_install(groups: &[people::LookGroup]) -> Vec<Self> {
        groups.iter().map(|g| LookGroup { looks: g.looks.clone(), extra: g.extra.clone() }).collect()
    }
}
impl ScriptStep {
    pub fn from_install(scripts: &[vehscript::Script]) -> Vec<Vec<Self>> {
        scripts.iter().map(|s| s.steps.iter().map(|s| ScriptStep { a: s.a, b: s.b, items: s.items.clone() }).collect()).collect()
    }
}
impl PeopleAnim {
    pub fn from_install(anims: &[people::Anim]) -> Vec<Self> {
        anims.iter().map(|a| PeopleAnim { dirs: a.dirs.iter().map(|d| d.iter().map(|f| PeopleFrame { layers: f.layers.clone(), tag: f.tag }).collect()).collect() }).collect()
    }
}
impl VehicleDescription {
    pub fn sprites(&self, sprites: Vec<crate::spr::Sprite>) -> vehicles::VehicleSprites {
        vehicles::VehicleSprites { sprites, types: self.types.iter().map(|t| vehicles::ObjectType {
            anims: t.anims.iter().map(|a| vehicles::Anim { dirs: a.dirs.iter().map(|d| d.iter().map(|f| vehicles::Frame { sprites: f.sprites.clone(), tag: 0 }).collect()).collect() }).collect(),
            parts: t.parts.iter().map(|p| vehicles::Part { kind: 0, dirs: p.dirs.iter().map(|d| vehicles::PartDir { dx: d.dx, dy: d.dy, frames: d.frames.clone() }).collect() }).collect(),
        }).collect() }
    }
    pub fn from_install(v: &vehicles::VehicleSprites) -> Self {
        Self { types: v.types.iter().map(|t| VehicleType {
            anims: t.anims.iter().map(|a| VehicleAnim { dirs: a.dirs.iter().map(|d| d.iter().map(|f| VehicleFrame { sprites: f.sprites.clone() }).collect()).collect() }).collect(),
            parts: t.parts.iter().map(|p| VehiclePart { dirs: p.dirs.iter().map(|d| VehiclePartDir { dx: d.dx, dy: d.dy, frames: d.frames.clone() }).collect() }).collect(),
        }).collect() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn install_fields_match() {
        let Some(g) = crate::test_game_dir() else { return };
        let p = people::parse(&g.read("Graphics/PeopleSprites.dat").unwrap()).unwrap();
        let v = vehicles::parse(&g.read("Graphics/VehicleAndStreetFurnitureSprites.dat").unwrap()).unwrap();
        let scripts = vehscript::parse(&g.read("Graphics/VehicleScript.vs").unwrap()).unwrap();
        let d = ActorDescription::from_install(&p, &v, &scripts);
        assert!(d.looks == p.looks && d.layer_bases == p.layer_bases);
        assert!(d.look_groups.len() == p.look_groups.len());
        for (a, b) in d.look_groups.iter().zip(&p.look_groups) { assert!(a.looks == b.looks && a.extra == b.extra); }
        assert!(d.anims.len() == p.anims.len());
        for (a, b) in d.anims.iter().zip(&p.anims) {
            assert!(a.dirs.len() == b.dirs.len());
            for (a, b) in a.dirs.iter().zip(&b.dirs) {
                assert!(a.len() == b.len());
                for (a, b) in a.iter().zip(b) { assert!(a.layers == b.layers && a.tag == b.tag); }
            }
        }
        assert!(d.vehicles.types.len() == v.types.len());
        for (a, b) in d.vehicles.types.iter().zip(&v.types) {
            assert!(a.anims.len() == b.anims.len() && a.parts.len() == b.parts.len());
            for (a, b) in a.anims.iter().zip(&b.anims) {
                assert!(a.dirs.len() == b.dirs.len());
                for (a, b) in a.dirs.iter().zip(&b.dirs) {
                    assert!(a.len() == b.len());
                    for (a, b) in a.iter().zip(b) { assert!(a.sprites == b.sprites); }
                }
            }
            for (a, b) in a.parts.iter().zip(&b.parts) {
                assert!(a.dirs.len() == b.dirs.len());
                for (a, b) in a.dirs.iter().zip(&b.dirs) { assert!(a.dx == b.dx && a.dy == b.dy && a.frames == b.frames); }
            }
        }
        assert!(d.scripts.len() == scripts.len());
        for (a, b) in d.scripts.iter().zip(&scripts) {
            assert!(a.len() == b.steps.len());
            for (a, b) in a.iter().zip(&b.steps) { assert!(a.a == b.a && a.b == b.b && a.items == b.items); }
        }
    }
    #[test]
    fn procedural_v1_expands_to_expected_coverage() {
        let d = ActorDescription::parse(r#"{"generated":"procedural-v1"}"#).unwrap();
        assert_eq!(d.looks.len(), 65_536);
        assert_eq!(d.looks[5][0], 1);
        assert_eq!(d.looks[5][1], u8::MAX);
        assert_eq!(d.anims.len(), 256);
        assert_eq!(d.anims[0].dirs.len(), 8);
        assert_eq!(d.anims[0].dirs[0].len(), 4);
        assert_eq!(d.anims[0].dirs[7][3].layers, vec![(31, 0)]);
        assert_eq!(d.anims[0].dirs[0][0].tag, 2);
        assert_eq!(d.vehicles.types.len(), 64);
        assert_eq!(d.vehicles.types[63].anims.len(), 256);
        assert_eq!(d.vehicles.types[63].anims[0].dirs[15].len(), 8);
        assert_eq!(d.vehicles.types[63].anims[0].dirs[15][7].sprites, vec![1_023]);
    }
    #[test]
    fn invented_roundtrip() {
        let d = ActorDescription {
            looks: vec![[3; people::LAYERS]],
            look_groups: vec![LookGroup { looks: vec![7], extra: vec![9] }],
            anims: vec![PeopleAnim { dirs: vec![vec![PeopleFrame { layers: vec![(11, 4)], tag: 6 }]] }],
            layer_bases: vec![vec![12]],
            vehicles: VehicleDescription { types: vec![VehicleType {
                anims: vec![VehicleAnim { dirs: vec![vec![VehicleFrame { sprites: vec![13] }]] }],
                parts: vec![VehiclePart { dirs: vec![VehiclePartDir { dx: -4, dy: 7, frames: vec![vec![5]] }] }],
            }] },
            scripts: vec![vec![ScriptStep { a: 4, b: 17, items: vec![(1, 3, 19)] }]],
        };
        assert_eq!(ActorDescription::parse(&d.write().unwrap()).unwrap(), d);
        assert!(ActorDescription::parse("{").is_err());
    }
}
