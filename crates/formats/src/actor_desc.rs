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
        match value.get("generated").and_then(serde_json::Value::as_str) {
            Some("procedural-v1") => return Ok(Self::generated_procedural_v1()),
            Some("procedural-v2") => return Ok(Self::generated_procedural_v2()),
            Some(other) => return Err(Error::Invalid(format!("actor description: unknown generated rule {other:?}"))),
            None => {},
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
    /// Whether `header` (a parsed `actors.json`) names one of the generated rules.
    pub fn is_generated(header: &serde_json::Value) -> bool {
        matches!(header["generated"].as_str(), Some("procedural-v1" | "procedural-v2"))
    }

    /// `procedural-v2`: the pictures of `procedural-v1` (same layers, bases and sprite numbers, so the same art fits)
    /// plus timing rules of our own for the simulation (docs/status/stage5-step10.md, section 1):
    /// - people animation `n` is the animation of action column `n` (the generated `ACTIONS` table maps every body set's
    ///   action `n` to animation `n`). All have 8 directions. A step byte is the distance moved per frame in sub-units,
    ///   signed: walking 2 (the generated art's stride is two map units per pose frame), running and fleeing 4 (twice
    ///   the walking pace), falling slides back 1 per frame for the first [`FALL_SLIDE`] frames. Standing is one frame,
    ///   walking and running [`CYCLE_FRAMES`], every other action [`ACTION_FRAMES`] (a one-shot or a short loop; the
    ///   action ends when the frame passes the count).
    /// - vehicles: the uniform picture layout of `procedural-v1`; sprite types 8, 9, 13, 14, 16 and 17 get two door
    ///   parts (left and right of the driver) and type 18 three (a rear door too): the code reads a door's offset from the
    ///   vehicle centre by facing and its frame count. Offsets are `lateral * right(h) + forward * ahead(h)` on 16 headings.
    /// - the 14 manoeuvres are arcs of whole headings (one heading = 22.5 degrees): see [`maneuvers_v2`].
    fn generated_procedural_v2() -> Self {
        let mut d = Self::generated_procedural_v1();
        for (n, anim) in d.anims.iter_mut().enumerate() {
            let (frames, step): (usize, fn(usize) -> u8) = match n {
                0 => (CYCLE_FRAMES, |_| WALK_STEP),
                1 | 3 => (CYCLE_FRAMES, |_| 2 * WALK_STEP),
                2 => (1, |_| 0),
                FALL_ACTION => (ACTION_FRAMES, |f| if f < FALL_SLIDE { 0xFF } else { 0 }),
                _ => (ACTION_FRAMES, |_| 0),
            };
            for (dir, frames_of_dir) in anim.dirs.iter_mut().enumerate() {
                *frames_of_dir = (0..frames).map(|f| PeopleFrame { layers: vec![((dir * 4 + f % 4) as u16, 0)], tag: step(f) }).collect();
            }
        }
        for (kind, t) in d.vehicles.types.iter_mut().enumerate() {
            let doors: &[(i32, i32)] = match kind {
                8 | 9 | 13 | 14 | 16 | 17 => &[(-DOOR_SIDE, DOOR_AHEAD), (DOOR_SIDE, DOOR_AHEAD)],
                18 => &[(-DOOR_SIDE, DOOR_AHEAD), (DOOR_SIDE, DOOR_AHEAD), (0, -DOOR_REAR)],
                _ => &[],
            };
            t.parts = doors.iter().map(|&(lateral, ahead)| VehiclePart {
                dirs: (0..16).map(|h| {
                    let a = f64::from(h) * std::f64::consts::TAU / 16.0;
                    let (right, fwd) = ((a.cos(), a.sin()), (a.sin(), -a.cos()));
                    let dx = f64::from(lateral) * right.0 + f64::from(ahead) * fwd.0;
                    let dy = f64::from(lateral) * right.1 + f64::from(ahead) * fwd.1;
                    VehiclePartDir { dx: dx.round() as i8, dy: dy.round() as i8, frames: vec![Vec::new(); DOOR_FRAMES] }
                }).collect(),
            }).collect();
        }
        d.scripts = maneuvers_v2();
        d
    }
    pub fn write(&self) -> Result<String> {
        serde_json::to_string_pretty(self).map_err(|e| Error::Invalid(format!("actor description: {e}")))
    }
}
/// Frames of a walking or running cycle, of an action animation, and the first frames of a fall that slide back.
const CYCLE_FRAMES: usize = 12;
const ACTION_FRAMES: usize = 12;
/// Sub-units a walker moves per frame (a runner moves twice as far).
const WALK_STEP: u8 = 2;
const FALL_SLIDE: usize = 6;
/// The action column that lays a person down (`sim::patrol::officer::die`).
const FALL_ACTION: usize = 13;
/// A door part: sideways from the vehicle centre, forward (a door), backward (a rear door), frames to open.
const DOOR_SIDE: i32 = 6;
const DOOR_AHEAD: i32 = 4;
const DOOR_REAR: i32 = 10;
const DOOR_FRAMES: usize = 4;

/// The 14 vehicle manoeuvres (`sim::tick::vehicle_move::Maneuvers`): 0 turn right (slow), 1 turn left (slow), 2 park,
/// 3 pull out, 4 U-turn, 5 drive around, 6 / 7 skid right / left, 8 / 9 pull in / out (two-stage), 10 / 11 change to the
/// left / right lane, 12 / 13 pull out from / in from parked. A step turns the heading by `a` whole headings (one
/// sixteenth of a turn, negative = left) and then drives `b` sub-units. The drive snaps the vehicle onto the next
/// way-point's lane when a manoeuvre ends. Finish on that lane to avoid jumping across the road.
pub fn maneuvers_v2() -> Vec<Vec<ScriptStep>> {
    let steps = |v: &[(i8, u16)]| -> Vec<ScriptStep> { v.iter().map(|&(a, b)| ScriptStep { a: a as u8, b, items: Vec::new() }).collect() };
    // Vehicle_route_corners (0x5F31E0) cuts BOTH approaches short by half a tile.
    // Vehicle_script_step (0x613B60) measures along the larger axis. At 22.5 degrees
    // a run of 16 adds floor(16*tan(pi/8)) = 6 on the other axis. Mirror the
    // segments about the diagonal to travel 6 + 16 + 20 + 6 = 48 on each axis.
    let corner = |turn| steps(&[(0, 6), (turn, 16), (turn, 20), (turn, 16), (turn, 6)]);
    // From kerb_lane (0x5F2F60) to lane_by_street_kind (0x614E10):
    // advance a quarter tile to the middle, finishing four units off the
    // dividing line. A 45 degree step moves equally on both axes.
    const TILE: u16 = 96;
    const QUARTER: u16 = TILE / 4;
    const KERB: u16 = QUARTER - 4;
    let park = |turn: i8, run| steps(&[(turn, KERB), (-turn, run - KERB)]);
    let change = |turn: i8| steps(&[(turn, TILE / 2), (-turn, TILE / 2)]);
    vec![
        corner(1),
        corner(-1),
        park(2, QUARTER),
        park(-2, TILE / 2),
        // Enter the next half tile, reverse and finish one lane to the left.
        steps(&[(0, 52), (-1, 8), (-1, 9), (-1, 10), (-1, 4), (-1, 10), (-1, 9), (-1, 8), (-1, 4)]),
        // 0x6121F0 starts the pass on the edge of the occupied tile.
        // Stay left through its middle and return at the far edge.
        steps(&[(-2, KERB), (2, TILE - 2 * KERB), (2, KERB), (-2, 1)]),
        corner(1),
        corner(-1),
        // The two-stage stop starts one tile earlier. Stay just inside the
        // approach half. From 48, the 48-unit pull-out can carry into the
        // next row before a turn. The lane snap only adjusts the sub-tile.
        steps(&[(0, TILE / 2), (0, TILE / 2), (2, KERB), (-2, QUARTER - KERB - 1)]),
        steps(&[(-2, KERB), (2, QUARTER - KERB), (0, TILE / 2), (0, TILE / 2)]),
        change(-2),
        change(2),
        // Outer lane offset in Vehicle_drive_script (0x6138A0).
        steps(&[(-2, QUARTER / 2), (2, QUARTER), (0, QUARTER / 2)]),
        steps(&[(2, QUARTER / 2), (-2, QUARTER + QUARTER / 2)]),
    ]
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
    fn procedural_v2_keeps_the_pictures_and_sets_its_own_timing() {
        let v1 = ActorDescription::parse(r#"{"generated":"procedural-v1"}"#).unwrap();
        let d = ActorDescription::parse(r#"{"generated":"procedural-v2"}"#).unwrap();
        // the same picture layout: looks, groups, layer bases and every picture number of every direction
        assert_eq!((&d.looks, &d.look_groups, &d.layer_bases), (&v1.looks, &v1.look_groups, &v1.layer_bases));
        assert_eq!(d.anims.len(), 256);
        for a in &d.anims {
            assert_eq!(a.dirs.len(), 8);
            for (dir, frames) in a.dirs.iter().enumerate() {
                assert!(frames.iter().enumerate().all(|(f, fr)| fr.layers == vec![((dir * 4 + f % 4) as u16, 0)]));
            }
        }
        let tags = |n: usize| d.anims[n].dirs[0].iter().map(|f| f.tag).collect::<Vec<_>>();
        assert_eq!((tags(0), tags(1), tags(3)), (vec![2; 12], vec![4; 12], vec![4; 12])); // walk, run, flee
        assert_eq!(tags(2), vec![0]); // stand: one frame
        assert_eq!(tags(13), [vec![0xFF; 6], vec![0; 6]].concat()); // the fall slides back, then lies
        assert_eq!(tags(7), vec![0; 12]);
        // door parts: two on the doored cars and trucks, three on the van, none elsewhere; offsets turn with the facing
        let counts: Vec<usize> = d.vehicles.types.iter().map(|t| t.parts.len()).collect();
        for (kind, n) in counts.iter().enumerate() {
            assert_eq!(*n, match kind { 8 | 9 | 13 | 14 | 16 | 17 => 2, 18 => 3, _ => 0 }, "type {kind}");
        }
        let car = &d.vehicles.types[9].parts;
        assert!(car.iter().all(|p| p.dirs.len() == 16 && p.dirs.iter().all(|x| x.frames.len() == 4)));
        // facing north (0): left door at -x, right door at +x; facing east (4): left door at -y, right at +y
        let at = |part: usize, dir: usize| (car[part].dirs[dir].dx.signum(), car[part].dirs[dir].dy.signum());
        assert_eq!((at(0, 0).0, at(1, 0).0, at(0, 4).1, at(1, 4).1), (-1, 1, -1, 1));
        // 14 manoeuvres of whole-heading arcs: a right turn is four steps of +1 heading, a U-turn eight of -1
        assert_eq!(d.scripts.len(), 14);
        assert_eq!(d.scripts[0].iter().map(|s| s.a as i8).sum::<i8>(), 4);
        assert_eq!(d.scripts[1].iter().map(|s| s.a as i8).sum::<i8>(), -4);
        assert_eq!(d.scripts[4].iter().map(|s| s.a as i8).sum::<i8>(), -8);
        for (n, script) in d.scripts.iter().enumerate().filter(|(n, _)| *n != 4 && *n != 0 && *n != 1 && *n != 6 && *n != 7) {
            assert_eq!(script.iter().map(|s| s.a as i8).sum::<i8>(), 0, "manoeuvre {n} ends on its first heading");
        }
        assert!(d.scripts.iter().flatten().all(|s| s.b > 0 && s.items.is_empty()));
        // From a quarter tile in, leave room for the short pull-out.
        let run = |n: usize| d.scripts[n].iter().map(|s| u32::from(s.b)).sum::<u32>();
        assert_eq!(24 + run(8) + run(3), 2 * 96 - 1);
        assert!(ActorDescription::parse(r#"{"generated":"procedural-v3"}"#).is_err());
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
