// SPDX-License-Identifier: GPL-3.0-or-later
//! The runtime tables the original builds from its data files at start-up (not saved): the street-view look
//! tables (`locations.dat`, game `+0x7B8`), the people tables `g_people` (`Heads.dat`), the walking-sprite sets
//! (game `+0x930`, the look groups of `PeopleSprites*.dat`) and the nickname count (`Names.dat`); plus the views
//! of saved state the person and business set-ups need: the name pool (game `+0x1210`, used grids from chunk 4),
//! the placement map and the gangs' territory test. Spec: docs/systems/world.md "Runtime tables built from the
//! data files". No I/O: the caller parses the files with `formats` and passes them in.

use super::World;
use crate::behaviour::Pos;
use crate::map::Map;
use crate::new_business::{BitGrid, BodyTables, FaceSlot, LookRecord, LookSequence, LookTables, OwnerConsts};
use crate::person::{CivilianConsts, IllegalConsts, PersonWorld, PlaceMap, SpriteTables, Territory};
use crate::rng::GameRng;
use formats::save::names_used::PairBitmap;

/// The tables built from the data files (identical for every game of an install).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[derive(canonical::Encode)]
pub struct GameAssets {
    /// `locations.dat` `table`: first look record of each category (game `+0x7B8 +0x78/+0x7C`).
    pub category_start: Vec<u32>,
    /// The look records (`+0x7BC`, 0x14 bytes: sequence indices, base piece `u16 +8`).
    pub look_records: Vec<LookRecord>,
    /// The piece sequences (`+0x0C`, 0x18 bytes: middle, extra, top).
    pub look_sequences: Vec<LookSequence>,
    /// The two colour lists (`+0x5C/+0x60`, `+0x64/+0x68`).
    pub colours: [Vec<u16>; 2],
    /// Door bytes of each look record (record `+0x0A..+0x0D`, −1 = none), for [`Map::doors`].
    pub doors: Vec<[i8; 4]>,
    /// `g_people +0x1C`, per name group: the portrait face indices for sex bit 0 / 1 (`Heads.dat` `parts`).
    pub portraits: Vec<[Vec<u32>; 2]>,
    /// `g_people +0x24`, per portrait face: the part counts in draw order (`kinds[4]`, `[3]`, `[2]`, `[5]`).
    pub face_parts: Vec<[i32; 4]>,
    /// Per portrait face: `i16 +0x14` (style), the walking-sprite set.
    pub face_style: Vec<i16>,
    /// Game `+0x930`: the walking-sprite sets (`PeopleSprites*.dat` look groups: looks, extra).
    pub sprite_sets: Vec<[Vec<u16>; 2]>,
    /// Name pool `+0x0C`: the number of nicknames (216; `HoodBase_init` draws `rand() % n`).
    pub nicknames: i32,
    /// `Names.dat`: per name group the first names for sex bit 0 / 1 (Latin-1 bytes), for the team name `+0x160`
    /// that `Lieutenant_from_hood` 0x499F80 gives a new lieutenant (`crate::actions::team_name`; run 35 M4).
    pub first_names: Vec<[Vec<Vec<u8>>; 2]>,
    /// `Names.dat`: per name group the surnames (list 2; `Name_get` kind 2, index `+0x3D`).
    pub surnames: Vec<Vec<Vec<u8>>>,
    /// `Names.dat`: the nickname strings (`Name_get` kind 3, index `+0x70`; [`GameAssets::nicknames`] is their count).
    pub nickname_names: Vec<Vec<u8>>,
    /// The people animation table of `PeopleSprites*.dat` (per animation x direction the frame steps), when
    /// loaded ([`GameAssets::with_people_anims`]): `TickState::new` takes it instead of the stand-in
    /// `PeopleAnims::fallback`, so the weekly steps that start goals (`Gang_ai_meetings` 0x6D6390) see the real
    /// frame / direction counts as the original does (the game loads the sprites at start-up).
    pub people_anims: Option<crate::tick::people::PeopleAnims>,
    /// Per sprite type of the vehicle sprite table (game `+0x940`, `VehicleAndStreetFurnitureSprites*.dat`): the
    /// direction count of its animation 0 (`**(table + type·0x10 + 4)`), which the new-city builders take their
    /// street furniture's directions modulo ([`GameAssets::with_vehicle_dirs`]; run 32 I). `None`: not loaded.
    pub furniture_dirs: Option<Vec<u8>>,
    /// Per sprite type of the same table: the part count (byte `+8` of the type's record; the vehicles' part arrays
    /// `+0x1C` / `+0x20`). Loaded with [`GameAssets::with_vehicle_dirs`].
    pub vehicle_parts: Option<Vec<u8>>,
    /// The frame count of sprite type 0x14 (the birds), animation 0, direction 0 (`Bird_ctor` 0x6240C0's frame draw).
    pub bird_frames: Option<u8>,
    /// `Graphics/Damage.dat`: the map markers' scripts and the overlay banks' frame counts (game `+0x7E8` /
    /// `+0x7F0`; [`GameAssets::with_damage`], `crate::map_markers`). `None`: not loaded (markers end at once).
    pub markers: Option<std::sync::Arc<crate::map_markers::MarkerData>>,
    /// `locations.dat` rubble tables (game `+0x7F4..+0x808`, `+0x818`): the destroyed-building looks of
    /// [`crate::damage_looks`].
    pub damage_looks: std::sync::Arc<crate::damage_looks::DamageLooks>,
}

impl GameAssets {
    /// Builds the tables from the parsed files: `graphics/Map Graphics/locations.dat`, a `Heads.dat` (all five
    /// shipped ones have the same people tables), the look groups of a `PeopleSprites*.dat` (the same in all four)
    /// and `Data/Names/Names.dat`.
    pub fn from_files(
        loc: &formats::locations::LocationsDat,
        heads: &formats::heads::Heads,
        look_groups: &[formats::people::LookGroup],
        names: &formats::names::Names,
    ) -> GameAssets {
        let groups = formats::actor_desc::LookGroup::from_install(look_groups);
        Self::from_descriptions(loc, heads, &groups, names)
    }

    pub fn from_descriptions(
        loc: &formats::locations::LocationsDat,
        heads: &formats::heads::Heads,
        look_groups: &[formats::actor_desc::LookGroup],
        names: &formats::names::Names,
    ) -> GameAssets {
        let kind = |f: &formats::heads::Face, i: usize| f.kinds.get(i).map_or(0, |&v| v as i32);
        GameAssets {
            category_start: loc.table.clone(),
            look_records: loc.records.iter().map(|r| LookRecord { seqs: r.bytes.clone(), base: r.a }).collect(),
            look_sequences: loc
                .sequences
                .iter()
                .map(|[mid, extra, top]| LookSequence { mid: mid.clone(), extra: extra.clone(), top: top.clone() })
                .collect(),
            colours: [loc.lists[0].clone(), loc.lists[1].clone()],
            doors: loc.records.iter().map(|r| r.b.to_le_bytes().map(|b| b as i8)).collect(),
            portraits: heads.parts.iter().map(|(a, b)| [a.clone(), b.clone()]).collect(),
            face_parts: heads.faces.iter().map(|f| [kind(f, 4), kind(f, 3), kind(f, 2), kind(f, 5)]).collect(),
            face_style: heads.faces.iter().map(|f| f.style as i16).collect(),
            sprite_sets: look_groups.iter().map(|g| [g.looks.clone(), g.extra.clone()]).collect(),
            nicknames: names.nicknames.len() as i32,
            first_names: names
                .groups
                .iter()
                .map(|g| [0, 1].map(|s| g.lists[s].iter().map(|n| n.chars().map(|c| c as u32 as u8).collect()).collect()))
                .collect(),
            surnames: names.groups.iter().map(|g| g.lists[2].iter().map(|n| latin1(n)).collect()).collect(),
            nickname_names: names.nicknames.iter().map(|n| latin1(n)).collect(),
            people_anims: None,
            furniture_dirs: None,
            vehicle_parts: None,
            bird_frames: None,
            markers: None,
            damage_looks: std::sync::Arc::new(crate::damage_looks::DamageLooks::from_locations(loc)),
        }
    }

    /// `Name_get` 0x58DEC0(index, group, which, sex) on game `+0x1210`: `which` 1 = the first name (list 0, or list
    /// 1 when `sex` != 0), 2 = the surname (list 2), 3 = the nickname (the nickname list, group and sex unused);
    /// other kinds `None` (the original returns 0). Out-of-range indices are `None` (the original reads past).
    pub fn name_get(&self, index: u8, group: u8, which: u8, sex: u8) -> Option<&[u8]> {
        let (i, g) = (usize::from(index), usize::from(group));
        match which {
            1 => self.first_names.get(g)?[usize::from(sex != 0)].get(i).map(|v| v.as_slice()),
            2 => self.surnames.get(g)?.get(i).map(|v| v.as_slice()),
            3 => self.nickname_names.get(i).map(|v| v.as_slice()),
            _ => None,
        }
    }

    /// Adds [`GameAssets::markers`] from `Graphics/Damage.dat`.
    pub fn with_damage(mut self, d: &formats::locations::DamageDat) -> GameAssets {
        self.markers = Some(std::sync::Arc::new(crate::map_markers::MarkerData::from_damage(d)));
        self
    }

    /// The marker scripts of a pack's `world/damage.json` (the same field as [`GameAssets::with_damage`]).
    pub fn with_pack_damage(mut self, d: &formats::locations::PackDamage) -> GameAssets {
        self.markers = Some(std::sync::Arc::new(crate::map_markers::MarkerData::from_pack(d)));
        self
    }

    /// Adds the people animation table of a `PeopleSprites*.dat` (see [`GameAssets::people_anims`]).
    pub fn with_people_anims(mut self, s: &formats::people::PeopleSprites) -> GameAssets {
        self.people_anims = Some(crate::tick::people::PeopleAnims::from_sprites(s));
        self
    }

    /// Adds [`GameAssets::furniture_dirs`] from a `VehicleAndStreetFurnitureSprites*.dat`.
    pub fn with_vehicle_dirs(self, s: &formats::vehicles::VehicleSprites) -> GameAssets {
        self.with_vehicle_description(&formats::actor_desc::VehicleDescription::from_install(s))
    }

    pub fn with_vehicle_description(mut self, s: &formats::actor_desc::VehicleDescription) -> GameAssets {
        self.furniture_dirs = Some(s.types.iter().map(|t| t.anims.first().map_or(0, |a| a.dirs.len().min(255) as u8)).collect());
        self.vehicle_parts = Some(s.types.iter().map(|t| t.parts.len().min(255) as u8).collect());
        self.bird_frames = s.types.get(0x14).and_then(|t| t.anims.first()).and_then(|a| a.dirs.first()).map(|d| d.len().min(255) as u8);
        self
    }

    /// Adds only [`GameAssets::vehicle_parts`] from a `VehicleAndStreetFurnitureSprites*.dat` (run 43 n: the part
    /// count of the cars made while ticking, `police_car`).
    pub fn with_vehicle_parts(self, s: &formats::vehicles::VehicleSprites) -> GameAssets {
        self.with_vehicle_part_description(&formats::actor_desc::VehicleDescription::from_install(s))
    }

    pub fn with_vehicle_part_description(mut self, s: &formats::actor_desc::VehicleDescription) -> GameAssets {
        self.vehicle_parts = Some(s.types.iter().map(|t| t.parts.len().min(255) as u8).collect());
        self
    }

    /// Borrowed views in the shapes `sim::new_business` / `sim::person` take.
    pub fn views(&self) -> AssetViews<'_> {
        AssetViews {
            a: self,
            bodies: self.portraits.iter().map(|[m, f]| [m.as_slice(), f.as_slice()]).collect(),
            sets: self.sprite_sets.iter().map(|[l, e]| [l.as_slice(), e.as_slice()]).collect(),
        }
    }
}

/// See [`GameAssets::views`].
pub struct AssetViews<'a> {
    a: &'a GameAssets,
    bodies: Vec<[&'a [u32]; 2]>,
    sets: Vec<[&'a [u16]; 2]>,
}

impl<'a> AssetViews<'a> {
    pub fn looks(&self) -> LookTables<'_> {
        LookTables {
            category_start: &self.a.category_start,
            records: &self.a.look_records,
            sequences: &self.a.look_sequences,
            colours0: &self.a.colours[0],
            colours1: &self.a.colours[1],
        }
    }

    pub fn bodies(&self) -> BodyTables<'_> {
        BodyTables { bodies: &self.bodies, parts: &self.a.face_parts }
    }

    pub fn sprites(&self) -> SpriteTables<'_> {
        SpriteTables { sets: &self.sets, body_set: &self.a.face_style }
    }
}

/// `Map_tile_at` / block land value / `Building_street_door` 0x6071E0 (`crate::path::street_door`, run on a copy
/// of the position) for the random placements of `sim::person`.
impl PlaceMap for Map {
    fn blocks(&self) -> (i32, i32) {
        (self.blocks_w, self.blocks_h)
    }

    fn tile_kind(&self, x: i32, y: i32) -> Option<i8> {
        let t = self.tile(x, y)?;
        // A linked kind-3 / 9 part (vtable 0x781260) forwards virtual `+0x20` to its anchor `+0x6C`: a house's
        // kind-3 part answers 9 (emulator, Game_new_city seed 1 step 13, run 13).
        if let (3 | 9, Some((ax, ay))) = (t.kind, t.anchor) {
            if let Some(a) = self.tile(i32::from(ax), i32::from(ay)) {
                return Some(a.kind as i8);
            }
        }
        Some(t.kind as i8)
    }

    fn land_value(&self, x: i32, y: i32) -> u8 {
        self.block(x / 5, y / 5).map_or(0, |b| b.density)
    }

    fn street_door(&self, x: i32, y: i32, rng: &mut GameRng) -> bool {
        let mut p = Pos { x: x as i16, y: y as i16, sx: 0x30, sy: 0x30 };
        crate::path::street_door(self, rng, &mut p)
    }
}

/// The four gangs' territory grids (gang `+0x54C` = the saved `Gang::grid_b`, see week_run.md) for the test
/// 0x6096B0: gang g exists and the bit (x / 5, y / 5) (C division) is set; outside the grid → false.
/// Every slot counts as present, as in the original (run 49 b): the game slots `+0x1FC..+0x208` are only written by
/// the gang creators and `Gang_succession` 0x6D1410, never cleared, so a gang out of the game (gang 3
/// in the saves) still has its object and grid.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GangGrids(pub Vec<formats::save::objects::BitGrid>);

impl Territory for GangGrids {
    fn in_area(&self, gang: usize, x: i16, y: i16) -> bool {
        let Some(g) = self.0.get(gang) else { return false };
        let (bx, by) = (i32::from(x) / 5, i32::from(y) / 5);
        if bx < 0 || by < 0 || bx >= g.w as i32 || by >= g.h as i32 {
            return false;
        }
        let i = (by * g.w as i32 + bx) as usize;
        g.data.get(i >> 3).is_some_and(|b| b & (0x80 >> (i & 7)) != 0)
    }
}

/// Owned state for one batch of person set-ups (take it from the World with [`World::person_kit`], run the
/// inits with [`PersonKit::person_world`], write it back with [`World::store_person_kit`]): the name pool, the id
/// counter (game `+0x16F4`), the placement map and the territory grids.
#[derive(Debug, Clone)]
pub struct PersonKit {
    pub names: Vec<FaceSlot>,
    pub next_id: i32,
    /// Run 82 t: the shared place map ([`World::place_map_shared`]: no copy of a Huge map per kit).
    pub map: std::sync::Arc<Map>,
    pub territory: GangGrids,
    pub owner: OwnerConsts,
    pub civilian: CivilianConsts,
    pub illegal: IllegalConsts,
    pub nicknames: i32,
}

impl PersonKit {
    pub fn person_world<'a>(&'a mut self, v: &'a AssetViews<'a>) -> PersonWorld<'a> {
        PersonWorld {
            owner: self.owner,
            civilian: self.civilian,
            faces: &mut self.names,
            bodies: v.bodies(),
            sprites: v.sprites(),
            map: &*self.map,
            territory: &self.territory,
            next_id: &mut self.next_id,
        }
    }
}

fn grid_of(b: &PairBitmap) -> BitGrid {
    BitGrid { w: b.firsts as i32, h: b.lasts as i32, bits: b.bytes.clone() }
}

impl World {
    /// Adds the data-file tables (see [`GameAssets::from_files`]).
    pub fn with_assets(mut self, assets: GameAssets) -> World {
        self.assets = Some(assets);
        self
    }

    /// The name pool (game `+0x1210`) as `sim::new_business::FaceSlot`s, one per Names.dat group: first-name
    /// counts per sex and surname count, and the used grids from chunk 4 (`World::names_used`). The counts are those of
    /// Names.dat (the records `+0x0C..+0x14`, which a load leaves alone); only the grids take the size in the file. The
    /// tutorials were saved with fewer names in one group, so there the two differ: a name beyond the grid always reads
    /// as free. Without the assets the grid's size stands in.
    pub fn name_pool(&self) -> Vec<FaceSlot> {
        let names = self.assets.as_ref();
        self.names_used
            .groups
            .iter()
            .enumerate()
            .map(|(k, [m, f])| {
                let count = |list: Option<&Vec<Vec<u8>>>, saved: u32| list.map(Vec::len).filter(|&n| n > 0).map_or(saved as i32, |n| n as i32);
                let firsts = |sex: usize| names.and_then(|a| a.first_names.get(k)).map(|g| &g[sex]);
                FaceSlot {
                    cols: [count(firsts(0), m.firsts), count(firsts(1), f.firsts)],
                    rows: count(names.and_then(|a| a.surnames.get(k)), m.lasts),
                    used: [grid_of(m), grid_of(f)],
                }
            })
            .collect()
    }

    /// Writes the used grids of [`World::name_pool`] back into chunk 4.
    pub fn set_name_pool(&mut self, pool: &[FaceSlot]) {
        for (g, s) in self.names_used.groups.iter_mut().zip(pool) {
            for (b, grid) in g.iter_mut().zip(&s.used) {
                b.bytes.clone_from(&grid.bits);
            }
        }
    }

    /// The city map of the current state with the door bytes of the look records (when assets are present).
    pub fn place_map(&self) -> Map {
        // run 65 a: through the cache (only the blocks changed since the last call are rebuilt)
        let mut m = Map::from_game_cached(&self.game, &self.map_cache);
        if let Some(a) = &self.assets {
            m.doors.clone_from(&a.doors);
        }
        m
    }

    /// Run 82 f: [`World::place_map`] shared and read-only: the same map until the city's blocks (or the other
    /// inputs, or the door table) change, without a copy per call (`Map::from_game_shared`).
    pub fn place_map_shared(&self) -> std::sync::Arc<Map> {
        Map::from_game_shared(&self.game, &self.map_cache, self.assets.as_ref().map(|a| &a.doors))
    }

    /// The constants of `Actor_init` (OWNER_*), `Civilian_init` (CIVILIAN_*) and `HoodBase_init`
    /// (ILLEGALPERSON_*, loyalty).
    pub fn person_consts(&self) -> (OwnerConsts, CivilianConsts, IllegalConsts) {
        let c = &self.tables.constants;
        (
            OwnerConsts {
                hostility_base: c.owner_hostility_base,
                hostility_range: c.owner_hostility_range,
                fear_base: c.owner_fear_base,
                fear_range: c.owner_fear_range,
                squeal_base: c.owner_squeal_base,
            },
            CivilianConsts {
                hostility_base: c.civilian_hostility_base,
                hostility_range: c.civilian_hostility_range,
                fear_base: c.civilian_fear_base,
                fear_range: c.civilian_fear_range,
            },
            IllegalConsts {
                hostility_base: c.illegalperson_hostility_base,
                hostility_range: c.illegalperson_hostility_range,
                fear_base: c.illegalperson_fear_base,
                fear_range: c.illegalperson_fear_range,
                loyalty_base: c.loyalty_base,
                loyalty_range: c.loyalty_range,
            },
        )
    }

    /// Everything a batch of person set-ups needs from the World; `None` without assets.
    pub fn person_kit(&self) -> Option<PersonKit> {
        let a = self.assets.as_ref()?;
        let (owner, civilian, illegal) = self.person_consts();
        let territory = GangGrids(
            (0..self.gangs.len())
                .map(|i| match &self.obj(self.gangs[i].boss).data {
                    super::ObjData::Gang(g) => g.grid_b.clone(),
                    _ => formats::save::objects::BitGrid { w: 0, h: 0, data: vec![].into() },
                })
                .collect(),
        );
        Some(PersonKit {
            names: self.name_pool(),
            next_id: self.game.city.g_16f4 as i32,
            map: self.place_map_shared(),
            territory,
            owner,
            civilian,
            illegal,
            nicknames: a.nicknames,
        })
    }

    /// Writes the name pool and the id counter of a kit back.
    pub fn store_person_kit(&mut self, kit: &PersonKit) {
        self.set_name_pool(&kit.names);
        self.game.city.g_16f4 = kit.next_id as u32;
    }
}

fn latin1(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tutorials hold a smaller used grid for one group than Names.dat has names: the counts are the file's own.
    #[test]
    fn the_name_pool_counts_names_dat() {
        let Ok(g) = formats::GameDir::locate(&[]) else { return };
        let (Ok(tables), Ok(raw), Ok((names, _))) = (formats::tables::Tables::load(&g), g.read("Tutorials/Tutorial1.dat"), formats::names::load(&g)) else { return };
        let (Ok(loc), Ok(heads)) = (formats::locations::load_locations(&g), formats::heads::load(&g, "Graphics/Interface/640/Heads.dat")) else { return };
        let w = World::from_save(formats::save::parse(&raw).unwrap(), tables);
        let saved = w.name_pool();
        let w = w.with_assets(GameAssets::from_files(&loc, &heads, &[], &names));
        let pool = w.name_pool();
        let count = |k: usize, l: usize| names.groups[k].lists[l].len() as i32;
        for (k, s) in pool.iter().enumerate() {
            assert_eq!((s.cols, s.rows), ([count(k, 0), count(k, 1)], count(k, 2)), "group {k}");
            assert_eq!(s.used, saved[k].used, "the grids stay as saved");
        }
        assert!(pool.iter().zip(&saved).any(|(a, b)| a.cols != b.cols), "one group is smaller in the file");
    }
}
