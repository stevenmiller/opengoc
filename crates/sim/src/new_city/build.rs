// SPDX-License-Identifier: GPL-3.0-or-later
//! A new city as a [`World`]: `Game_new_city` 0x654C50 from the seed up to and including `Population_week`
//! (draw-exact on seed 1: test `new_city_people`). The pipeline of the step tests as one library call, for
//! `game` to start a new city from.
//!
//! Order: blocks + `Economy_new` (steps 1-9), trams (10), the map + start vehicles (11), the people of steps 13-18
//! ([`super::people::people`]), the HQ pass (20, [`super::start::hq_pass`]), then the World: scenario template
//! ([`super::template`]), class prototypes, the city, the building owners ([`super::owners::place_owners`], HQ
//! buildings excluded), the step-16/17 controllers ([`super::people::place_site_people`]), the name pool and id
//! counter, the seed, and `Population_week` 0x661160 (step 21).
//!
//! The set-up of the new-game screens ([`NewGameSettings`], run 26 piece M): the launch dwords go to game `+0x25A8`;
//! economy → `+0xA04` (step 7), money → each gang's cash (`Gang_init`), hoods → the members of
//! `Gang_new_city_members` 0x6CC190 (step 21, typed hoods included), businesses → the buildings each gang owns near
//! its HQ ([`super::start::claim_businesses`]), player record 0 → gang 0's names / sex / face (`Gang_init`), the
//! colour → game `+0x214` (0x46B7C0, before `Game_new_city`).
//!
//! `TODO` (the World is not complete): the objects of trams, birds, groups, civilians, court staff, FBI, the
//! lieutenants and the members of 0x6CC190 (records only); owner `Actor_init` values (owners have ids only);
//! creation order / object ids.

use crate::population_week::{population_week, PopulationError, PopulationWeek};
use crate::rng::GameRng;
use crate::world::{ObjData, ObjId, World};

use super::people::People;
use super::start::GangStart;
use super::start_vehicles::{spawn_vehicles, Dirs};
use super::steps::{spawn_trams, start_vehicle_count};
use super::{create_blocks, economy_new, CityPlan, StreetTiles};

/// City size in blocks: a constant of `Game_ctor` 0x650EE0 (game `+0x2C8` = 0x28, `+0x2CC` = 0x20, tiles 200 x
/// 160); no set-up value changes it.
pub const SIZE: (i32, i32) = (crate::map_size::MapSize::ORIGINAL.blocks_w as i32, crate::map_size::MapSize::ORIGINAL.blocks_h as i32);

/// What [`build`] returns: the World after `Population_week` and the records of the steps before.
pub struct NewCity {
    pub world: World,
    pub plan: CityPlan,
    pub people: People,
    /// One per gang slot (4 in the original; Fan 2..8, run 82 y).
    pub gangs: Vec<GangStart>,
    pub population: PopulationWeek,
    /// The `Gang_new_city_members` 0x6CC190 calls, one per gang (always `Some` since run 26).
    pub members: Option<Vec<super::people::GangMembers>>,
    /// The buildings each gang owns from the start besides its HQ (set-up businesses − 1;
    /// [`super::start::claim_businesses`]).
    pub claims: Vec<Vec<(i32, i32)>>,
    /// The three informers of `Type24_week` 0x6633F0 (game list `+0x144`).
    pub informers: Vec<crate::world::ObjId>,
    /// The generator seeds after `Type24_week` (row 0x656498) and after the 8 `Economy_week_drift` (rows 0x6564AC /
    /// 0x6564C9).
    pub seed_informers: u32,
    pub seed_drift: u32,
    /// The generator seed after the policemen's `Civilian_week` (the first 400 draws of row 0x65652B on seed 1).
    pub seed_policemen: u32,
    /// `Police_allocate_stations` 0x574DF0 and the seed after it.
    pub stations: Option<crate::police_week::StationsWeek>,
    pub seed_stations: u32,
    /// The seed after 0x576B30 / 0x576F50 (seed 1: 32 draws after the stations, emulator draw 1245076).
    pub seed_sweep: u32,
    /// The guards / patrols / 0x576B30 / 0x576F50 / `Police_allocate_patrols` 0x577450 step (`TODO`: not yet
    /// draw-exact, see the test `build_seed1`).
    pub patrols: Option<crate::police_week::PatrolsWeek>,
    /// `Police_allocate_patrols` 0x577450 as [`super::patrols::area_patrols`] (the World is the one after it).
    pub area: Option<super::patrols::AreaPatrols>,
    /// The seed after the FBI agents' `Civilian_week` (seed 1: emulator draw 1269681). The World's seed is the one
    /// after the last draw of `Game_new_city` (`super::week_tail`; seed 1: emulator draw 1269866).
    pub seed_agents: u32,
    /// The end of `Fbi_investigations` 0x4F5AE0 (`super::week_tail::fbi_investigations_rest`; seed 1: emulator
    /// draws 1269682..1269698).
    pub fbi: super::week_tail::FbiRest,
    /// The four `Gang_week_update` 0x6CFB30 calls: the start cars' weekly (seed 1: emulator draws 1269699..1269714).
    pub car_weeks: super::week_tail::CarWeeks,
    /// The gangs' start cars (step 22, gang order).
    pub start_cars: Vec<ObjId>,
    /// `Block_week` on every block (run 34 T; run 34 Y: never draws on a new city, see
    /// [`super::week_tail::block_weeks`]).
    pub block_week: super::week_tail::BlockWeek,
}

/// The new-game settings `Game_new_city` reads: the launch block 0x902910 (its 10 set-up dwords `+0x04`, copied to
/// game `+0x25A8` in step 2, and the four player records `+0x34 + 0x54 g` of `Gang_init`) and what `App_start_game`
/// 0x72BA90 sets before it with 0x46B7C0 (the `GangIsAi` bytes, the gang colours game `+0x214`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewGameSettings {
    /// Game `+0x25BD`: the Opponents choice of the new-game screen (setup `+0xA8D`, byte 1 of launch dword 5):
    /// 0 Passive, 1 Normal, 2 Aggressive, 3 Random. Read by the mayor (`steps::mayor_init`), the police chief
    /// (`steps::police_chief_attitudes`), the policemen's / FBI agents' stats, the gang profiles and the HQ search.
    /// Overrides byte 1 of `launch[5]`.
    pub opponents: u8,
    /// `GangIsAi` 0x46C4B0 per gang (players `[0x7C0014]` byte `+0x5FC + g`). Single player: 0x46B7C0 sets every
    /// gang but gang 0 to AI ([`NewGameSettings::single_player`]).
    pub ai: [bool; 4],
    /// The launch dwords `+0x04` (game `+0x25A8..+0x25CF`): objective, three targets, resolution, economy |
    /// opponents << 8, money, hoods, businesses, 0 (`game::setup::Setup::to_g25a8`). See [`Self::economy`],
    /// [`Self::money`], [`Self::hoods`], [`Self::businesses`].
    pub launch: [u32; 10],
    /// The player records 0x902944 + 0x54 g passed to `Gang_init` 0x6CBE10 (record 0 = the Change Details leader in
    /// a single-player game; `None` or an empty first name = the gang keeps the names `HoodBase_init` picked).
    pub leaders: [Option<crate::new_game::LeaderDetails>; 4],
    /// Record 0's gang colour `+0x20` (0 red, 1 green, 2 blue, 3 gold): 0x46B7C0 (single player) makes it gang 0's
    /// colour, game byte `+0x214`, and gives gangs 1..3 the other colours in ascending order; game `+0x505` (the
    /// local gang) = 0. `None`: both are left as the template has them (the emulated runs start at
    /// `Game_new_city`, without 0x46B7C0).
    pub colour: Option<u8>,
    /// Fan edition (run 81 f, `crate::gang_difficulty`): each gang slot's own difficulty (0..=3, or
    /// `gang_difficulty::FOLLOW` / past the end: [`Self::opponents`]). Steers only the slot's `Gang_ctor` profile
    /// draw here and becomes `World::gang_difficulty`. Empty in the Legacy edition.
    pub gang_difficulty: Vec<u8>,
    /// The city size in blocks (owner answer Q1, run 82 c): `MapSize::ORIGINAL` (40 × 32, `Game_ctor`'s constant,
    /// the original's code and draws; the Legacy edition never sets anything else) or a Fan large city such as
    /// `MapSize::HUGE` (80 × 64, the Fan layout stage `new_city::large`).
    pub size: crate::map_size::MapSize,
    /// Street name pools for a large city's extra streets (`Data\Street.ver`, `Data\Street.hor`, one name per
    /// line; [`super::streets::extend`]). Empty: the extra streets repeat the template's names. Unused on a city
    /// of the original size (it keeps the template's names, as the port always did).
    pub street_pool: (Vec<Vec<u8>>, Vec<Vec<u8>>),
    /// The number of gang slots (run 82 y, Fan "up to 8 gangs", owner answer 1: 2..=8, default 4 = the original).
    /// The gangs past the fourth are computer gangs ([`Self::is_ai`]) without player records.
    pub gangs: usize,
    /// The order counter (global 0x79D59C) the city's first order takes: 0 in a fresh program, the running count when
    /// New City or Restart replaces a city (`Game_clear` 0x653560 leaves it alone).
    pub first_serial: i16,
    /// The object counter (game `+0x16F4`) the city's first object takes, carried over in the same way.
    pub first_id: u32,
    /// The `Hoods.txt` records that entered the city before ([`formats::save::names_used::NamesUsed::tail`]), carried
    /// over in the same way. Empty: none.
    pub entered: Vec<u8>,
}

impl NewGameSettings {
    /// The EmuNewCity runs of a bare seed (launch dwords all 0: economy 0 Weak, Opponents 0; money, hoods and
    /// businesses 0, clamped to 2 hoods / 1 business; no player records; the players bytes left 0, all four gangs
    /// "human"), which the seed goldens pin. Run 34 T: economy 0, not 1 (every such run's game `+0x25BC` = 0 and
    /// `+0xA04` = 80: nc32i seed1 / real1, nc33c s2 / s6, nc34b s3 / s6 / s7, nc34l s3e).
    pub const EMULATOR: Self =
        Self { opponents: 0, ai: [false; 4], launch: [0; 10], leaders: [None, None, None, None], colour: None, gang_difficulty: Vec::new(), size: crate::map_size::MapSize::ORIGINAL, street_pool: (Vec::new(), Vec::new()), gangs: crate::gang_slots::ORIGINAL_GANGS, first_serial: 0, first_id: 0, entered: Vec::new() };

    /// A single-player game: gang `local` is the human's, the other three are AI, economy 1 Normal (the front end's
    /// default; the Opponents-2 emulator run nc33c/opp2 has it), the rest as [`Self::EMULATOR`].
    pub fn single_player(opponents: u8, local: usize) -> Self {
        Self { opponents, ai: std::array::from_fn(|g| g != local), launch: [0, 0, 0, 0, 0, 1, 0, 0, 0, 0], ..Self::EMULATOR }
    }

    /// The gang slots, clamped to [`crate::gang_slots::MIN_GANGS`]..=[`crate::gang_slots::MAX_GANGS`] (2..8, owner
    /// answer 1; 2 and 3 gangs since run 82 ab: the World and the save have no unused slots).
    pub fn gang_slots(&self) -> usize {
        self.gangs.clamp(crate::gang_slots::MIN_GANGS, crate::gang_slots::MAX_GANGS)
    }

    /// `GangIsAi` of gang slot `g` ([`Self::ai`] for 0..3; the Fan gangs past the fourth are computer gangs).
    pub fn is_ai(&self, g: usize) -> bool {
        self.ai.get(g).copied().unwrap_or(true)
    }

    /// Takes the set-up dwords (game `+0x25A8` layout); Opponents from byte 1 of dword 5.
    pub fn with_launch(mut self, launch: [u32; 10]) -> Self {
        self.launch = launch;
        self.opponents = (launch[5] >> 8) as u8;
        self
    }

    /// Game `+0x25BC` (byte 0 of dword 5): economy 0 Weak / 1 Normal / 2 Strong. Step 7 sets game `+0xA04` (economy
    /// `e_6c`) to 80 / 100 / 120; other values leave it.
    pub fn economy(&self) -> u8 {
        self.launch[5] as u8
    }
    /// Game `+0x25C0`: the starting money. `Gang_init` sets each gang's cash `+0x514` to it and `+0x518` to half.
    pub fn money(&self) -> i32 {
        self.launch[6] as i32
    }
    /// Game `+0x25C4` clamped to 2..=50 (written back): the starting hoods, the gang boss included
    /// ([`super::people::start_member_arg`]).
    pub fn hoods(&self) -> i32 {
        (self.launch[7] as i32).clamp(2, 50)
    }
    /// Game `+0x25C8` clamped to 1..=50 by 0x6566A0 (written back): each gang owns `businesses − 1` buildings near
    /// its HQ besides the HQ building ([`super::start::claim_businesses`]).
    pub fn businesses(&self) -> i32 {
        (self.launch[8] as i32).clamp(1, 50)
    }
}

/// 0x46B7C0 (single player) on game `+0x214..+0x217`: gang 0 gets the record-0 colour `c`, gangs 1..3 the other
/// colours in ascending order.
pub fn gang_colours(c: u8) -> [u8; 4] {
    gang_colours_n(c, 4).try_into().unwrap()
}

/// [`gang_colours`] for `gangs` gang slots (run 82 y): gangs 4.. take the Fan colours 4.. (purple, orange, cyan,
/// white; owner answer 2) in order.
pub fn gang_colours_n(c: u8, gangs: usize) -> Vec<u8> {
    let mut v = gang_colours_4(c).to_vec();
    v.extend((4..gangs).map(|g| g as u8));
    v.truncate(gangs.max(1));
    v
}

fn gang_colours_4(c: u8) -> [u8; 4] {
    let c = c & 3;
    let mut out = [c, 0, 0, 0];
    let mut free = (0..4u8).filter(|&k| k != c);
    for v in out.iter_mut().skip(1) {
        *v = free.next().unwrap_or(0);
    }
    out
}

/// The block presence count `+0x6A + g` of each gang's HQ block before the patrol allocation (see [`build`]).
pub const HQ_PRESENCE: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    /// The scenario World has no data-file assets (`World::with_assets`).
    NoAssets,
    /// The scenario has no Actor (the owners' prototype) or no person of type 0x1A / 0x1B / 0x1D.
    NoPrototype,
    /// A quadrant without an HQ candidate (the original's behaviour then is not read).
    NoHq,
    Population(PopulationError),
}

/// Builds the new city of `seed` (the generator state when `Game_new_city` creates the blocks) on a scenario World
/// (with assets; consumed as the template). See the module documentation for what is still missing.
pub fn build(scenario: World, seed: u32) -> Result<NewCity, BuildError> {
    build_with(scenario, seed, &NewGameSettings::EMULATOR)
}

/// [`build`] with the new-game settings. Opponents 1..3 make the HQ search move its start with `Pos_random_near`
/// (0x60B040, draws; `hq::find_hq_near`; Opponents 1 verified against the emulator in run 21, 2 / 3 not run).
/// The id base of an owner whose creation the generator's log does not name (none on the compared seeds).
pub const UNLOGGED_OWNER_ID: i32 = 1_000_000;

pub fn build_with(scenario: World, seed: u32, settings: &NewGameSettings) -> Result<NewCity, BuildError> {
    build_with_clock(scenario, seed, settings, None)
}

/// [`build_with`] with the live `GetTickCount` source for the gangs' Hall of Fame identities.
/// With no clock, keep the deterministic time used by the original-side harness.
pub fn build_with_clock(
    mut scenario: World,
    seed: u32,
    settings: &NewGameSettings,
    clock: Option<fn() -> u32>,
) -> Result<NewCity, BuildError> {
    // the saved-game layout first (run 33 C): the prototypes below are copied into the new objects, whose actor
    // bit fields must have the saved form's 13 bytes, or the written save does not load back (chunk 5)
    crate::new_game::to_saved_layout(&mut scenario);
    let assets = scenario.assets.clone().ok_or(BuildError::NoAssets)?;
    let views = assets.views();
    let mut tables = scenario.tables.clone();
    let cg = scenario.city_rules.hood_table(&tables.character_generation);
    // run 82 f (owner answers Q2, Q4): civilians, police, F.B.I. and the election minimum × the area on a large city
    settings.size.scale_constants(&mut tables.constants);
    // run 82 ae, FL2: the economy's city capacities × the area too (the generator builds to them)
    settings.size.scale_economics(&mut tables.economics);
    let mut rng = GameRng::new(seed);
    // `Game_clear` 0x653560 runs first in `Game_new_city` and frees every object; the order serial (global 0x79D59C)
    // is not the template's: 0 in a fresh program, the running count when a game is replaced. Measured (emulated seed 1): the first new resident's route head carries 36
    // (36 order serials are taken before the residents), and the serial the save stamps on every head is 2 941; the
    // port kept the template's last serial (3 534) and its residents took 3 535 onwards.
    scenario.order_serial = settings.first_serial;

    // steps 1-11
    // the scenario's constants and a cleared name pool: Economy_new's owners pick their faces from it first (run 34
    // B), the people of steps 13-18 after them
    let (owner, civilian, ic) = scenario.person_consts();
    let mut faces = scenario.name_pool();
    for s in &mut faces {
        for u in &mut s.used {
            u.bits.iter_mut().for_each(|b| *b = 0);
        }
    }
    // The 40 `Hoods.txt` records' "entered" bytes (`NamesUsed::tail`, read by `Hood_from_record` 0x6A24C0 and
    // `Population_week` step 1) are not the template's: 0 in a fresh program, those of the game before when one is
    // replaced (`Game_clear` 0x653560 leaves them). Fresh-process seed 1: 13 calls of 0x6A24C0 address only ten
    // distinct records, all from population refill (return 0x6611EB); three calls retry used rows. A final-table
    // probe found ten marked records, not thirteen. The port's cold-start save also has ten. Do not carry the
    // template's marks or invent three extra AI marks (docs/status/todo-verify.md).
    for (k, b) in scenario.names_used.tail.iter_mut().enumerate() {
        *b = settings.entered.get(k).copied().unwrap_or(0);
    }
    let (bw, bh) = (settings.size.blocks_w as i32, settings.size.blocks_h as i32);
    let mut plan = create_blocks(bw, bh, &mut rng);
    let mut t = StreetTiles::new(views.looks(), bw, bh)
        .with_economics(&tables.economics)
        .with_owner_init(owner, faces, views.bodies());
    economy_new(&mut plan, &mut rng, &mut t);
    let mut faces = t.take_faces();
    let owner_inits = t.owner_inits();
    let trams = spawn_trams(&mut rng, &plan);
    let (mut map, junctions) = super::world_map::map_and_junctions(&plan, &t);
    map.doors.clone_from(&assets.doors);
    // the quarter table: a new game keeps `Game_ctor` 0x650EE0's, equal to every file of the install (test
    // `new_city_vehicles::quarter_table_is_game_ctors`)
    map.quarters.clone_from(&scenario.game.chunk11.g_1220);
    let want = start_vehicle_count(&plan);
    let starts = spawn_vehicles(&mut rng, &mut map, want.min(settings.size.start_vehicle_cap()), Dirs { truck: 16, car: [16, 16] });
    // the object ids (game `+0x16F4`, run 33 C): Economy_new's owners take 0.., then the trams and the start
    // vehicles, then the people of steps 13-18 (EmuNewCity8 seed 1: owners 0..2110, trams 2111.., vehicles 2175..,
    // group leaders 2325.., civilians 2361..)
    let owner_tiles = t.owner_tiles();
    let first_tram_id = settings.first_id.wrapping_add(owner_tiles.len() as u32);

    // the scenario's prototypes
    let proto = scenario
        .lists
        .actors
        .iter()
        .find_map(|&x| scenario.obj(x).data.actor().cloned())
        .ok_or(BuildError::NoPrototype)?;
    let protos = super::template::prototypes(&scenario, &[0x1A, 0x1B, 0x1D, 0x24]);
    if protos.len() != 4 {
        return Err(BuildError::NoPrototype);
    }
    let gang_proto = super::gangs::proto(&scenario).ok_or(BuildError::NoPrototype)?;
    let police_proto = super::police::proto(&scenario).ok_or(BuildError::NoPrototype)?;
    // a car of the scenario: the gangs' start cars copy it (`week_tail::gang_start_car_weeks`)
    let car_proto = scenario
        .objects
        .iter()
        .find_map(|o| match &o.data {
            ObjData::Car(c) => Some((**c).clone()),
            _ => None,
        })
        .ok_or(BuildError::NoPrototype)?;
    let pop = super::populate::Protos::from_scenario(&scenario);
    let territory = crate::world::GangGrids(vec![]);
    let mut next_id = first_tram_id.wrapping_add((trams.len() + starts.len()) as u32) as i32;

    // steps 13-18 and the HQ pass
    let ht = super::hq::HqTables {
        profit_group: tables.economics.businesses.iter().map(|b| b.profit_group).collect(),
        income: &tables.income_groups,
        look_base3: views.looks().category_start[3] as i32,
    };
    let inp = super::start::HqInputs {
        tables: &ht,
        looks: views.looks(),
        cg: &cg,
        k: &tables.constants,
        ic: &ic,
        nicknames: assets.nicknames,
        opponents: settings.opponents,
    };
    let (people, gangs) = {
        let mut pw = crate::person::PersonWorld {
            owner,
            civilian,
            faces: &mut faces,
            bodies: views.bodies(),
            sprites: views.sprites(),
            map: &map,
            territory: &territory,
            next_id: &mut next_id,
        };
        let people = super::people::people_with(&mut pw, &tables.constants, &ic, assets.nicknames, settings, assets.bird_frames.unwrap_or(0), &mut rng);
        let gangs = super::start::hq_pass_n(&map, &inp, &mut pw, &[], settings.gang_slots(), &mut rng).ok_or(BuildError::NoHq)?;
        (people, gangs)
    };

    // the World
    let ctl = super::hq::controllers(&map, &[]);
    super::start::apply_hqs(&mut map, &gangs);
    let mut w = super::template::template(scenario);
    // the settings the World keeps: `GangIsAi` (chunk 6 per-player bytes), the set-up dwords game `+0x25A8` (step
    // 2; Opponents in byte 1 of dword 5, hoods / businesses written back clamped), the economy level `+0xA04` (step
    // 7) and, with a colour, 0x46B7C0's gang colours `+0x214` and local gang `+0x505`
    let mut per_player = crate::gang_slots::GangBytes::from_le_bytes(settings.ai.map(u8::from));
    for g in 4..settings.gang_slots() {
        per_player[g] = 1;
        // the free / alive byte game `+0x20C + g` (the template's four are 1)
        w.game.city.g_20c[g] = 1;
    }
    // Fan, 2..3 gangs (run 82 ab): the slots past the last gang are gone (no gang object, chunk); their alive and
    // `GangIsAi` bytes 0
    for g in settings.gang_slots()..crate::gang_slots::ORIGINAL_GANGS {
        per_player[g] = 0;
        w.game.city.g_20c[g] = 0;
    }
    w.values.per_player = per_player;
    let mut set = settings.launch;
    set[5] = set[5] & !0xFF00 | u32::from(settings.opponents) << 8;
    set[7] = settings.hoods() as u32;
    set[8] = settings.businesses() as u32;
    // run 82 f (owner answer Q3): the "control N blocks" goal × the area on a large city
    set[1] = (set[1] as i32).saturating_mul(settings.size.area_factor()) as u32;
    w.game.settings.g_25a8 = set;
    if let Some(v) = super::start_values(&super::Setup(set)).economy_a04 {
        w.game.economy.e_6c = v;
    }
    if let Some(c) = settings.colour {
        w.values.g_214 = crate::gang_slots::GangBytes::ZERO;
        for (g, &v) in gang_colours_n(c, settings.gang_slots()).iter().enumerate() {
            w.values.g_214[g] = v;
        }
        w.values.g_505 = 0;
    } else {
        for g in settings.gang_slots()..crate::gang_slots::ORIGINAL_GANGS {
            w.values.g_214[g] = 0;
        }
    }
    super::template::keep_prototypes(&mut w, protos);
    // the new city's own train and carriages (run 34 L, `super::train`: Train09_ctor, 0x52B820, Train09_reenter as
    // `Economy_new` ran them) replace the scenario's, keeping the objects (the train is a fixed member of the lists)
    if let Some(nt) = t.new_train() {
        let (mut rec, mut cars) = nt.records(plan.rail_col, &w.values.vehicle_templates);
        for v in std::iter::once(&mut rec.base).chain(cars.iter_mut().map(|c| &mut c.base)) {
            v.f_64.0[7] = v.f_64.0[7].wrapping_add(settings.first_id);
        }
        let train = w.lists.train;
        let ids: Vec<ObjId> = w.obj(train).child_list("carriages").to_vec();
        w.obj_mut(train).data = ObjData::Train(Box::new(rec));
        w.sync_game_id(train);
        for (id, c) in ids.into_iter().zip(cars) {
            w.obj_mut(id).data = ObjData::TrainCarriage(Box::new(c));
            w.sync_game_id(id);
        }
    }
    // ... and the kind-7 tiles `TileKind7_setup` 0x55E8B0 made: their `+0x48` = 999 is the saved `v_44[1]`
    // (emulated seed 1: 13 of the 29 kind-7 tiles, the other 16 keep the constructor's 0)
    let k7_ctor: std::collections::HashSet<(i32, i32)> = t.kind7_constructed().into_iter().collect();
    super::template::set_city_with(&mut w, &map, &|x, y| t.record(x, y), &|x, y| k7_ctor.contains(&(x, y)));
    // the river band `+0x14D8` / `+0x14D9` (chunk 0, the vehicle router's slow-search rows) is the generator's
    // (run 49 E2: the scenario's 105 / 129 stayed; EmuNewCity8 `G` lines of 11 dumps, test
    // `run33_newcity::chunk_constants_against_g_lines`)
    // the save's bytes (a Fan large city's wide band waits for the V2 save, docs/fan_large_city.md step 4)
    w.game.chunk0.g_14d8 = plan.river_top as u16;
    w.game.chunk0.g_14d9 = plan.river_bottom as u16;
    // each block's `+0x69` = `Block_ctor` 0x545890's `rand() & 3` (saved; run 48 E: the port wrote 0, the emulator
    // end maps keep the constructor's value, test `new_city_settings::block_69_set1`)
    for (b, pb) in w.game.city.blocks.iter_mut().zip(&plan.blocks) {
        b.b_69 = pb.f69;
    }
    // the new map's junctions (0x5382B0 empties the table first; no vehicle is queued at a new junction)
    w.game.city.slots = junctions;
    w.game_links.retain(|l| l.field != "slots.+0x18" && l.field != "slots.+0x1C");
    // the tram avenues (game `+0x320 + 0x44·i` columns, `+0x430 + 0x44·i` rows; chunk 2 `per_player[i]`): the new
    // city's own, not the scenario's (run 33 C; the vehicle router and the news read them)
    // (a Fan large city's 6 + 6: the first four here, the rest in `avenues_more`, saved in the V2 layout)
    for i in 0..4 {
        w.game.city.per_player[i] = [plan.tram_cols[i] as u32, plan.tram_rows[i] as u32];
    }
    w.game.city.avenues_more = (4..plan.tram_cols.len()).map(|i| [plan.tram_cols[i] as u32, plan.tram_rows[i] as u32]).collect();
    if settings.size.is_large() {
        super::streets::extend(&mut w.game.street_names, settings.size, &settings.street_pool, seed);
    }
    // ... and its civic buildings / special blocks (game `+0x23F0`: the court the judges stand at, the city hall,
    // the police HQ, the docks and station of the deliveries, ...), not the scenario's
    w.game.city.recs_23f0 = super::template::civic_records(&plan);
    let hq_buildings: Vec<(i32, i32)> = gangs.iter().map(|g| g.site.building).collect();
    // each building's owner is the last one Economy_new made on its tile (id = its creation index), in creation
    // order (game list `+0x27C`); a tile the log does not name keeps a stand-in id (`UNLOGGED_OWNER_ID` + n)
    let mut last: std::collections::HashMap<(i32, i32), usize> = Default::default();
    for (k, p) in owner_tiles.iter().enumerate() {
        if let Some(p) = p {
            last.insert(*p, k);
        }
    }
    // run 34 T: the business / house set-ups of those last owners' buildings (start percent, bank, efficiency,
    // protection), the HQ buildings with the HQ pass's size byte
    {
        let setups_of = t.owner_setups();
        let mut setups: Vec<((i32, i32), super::OwnerSetup)> =
            last.iter().filter_map(|(&pos, k)| setups_of.get(k).map(|&s| (pos, s))).collect();
        setups.sort_by_key(|s| s.0);
        let hq: Vec<((i32, i32), u8)> = gangs.iter().map(|g| (g.site.building, super::week_tail::hq_size(g.site.group))).collect();
        super::template::apply_setups(&mut w, &setups, &hq);
    }
    let mut created: Vec<(usize, (i32, i32))> =
        ctl.iter().filter(|pos| !hq_buildings.contains(pos)).map(|&pos| (last.get(&pos).copied().unwrap_or(usize::MAX), pos)).collect();
    // run 34 B: owners whose building a later block type deleted stay in the list (at (0, 0), no tile); the HQ
    // buildings' owners do not (the HQ pass removes them)
    let kept: std::collections::HashSet<usize> = created.iter().map(|o| o.0).collect();
    let orphans: Vec<usize> = owner_tiles
        .iter()
        .enumerate()
        .filter(|&(k, p)| p.is_some_and(|p| !hq_buildings.contains(&p)) && !kept.contains(&k))
        .map(|(k, _)| k)
        .collect();
    created.extend(orphans.iter().map(|&k| (k, (-1, -1))));
    created.sort_by_key(|o| o.0);
    let numbered = |mut i: crate::new_business::ActorInit| {
        i.id += settings.first_id as i32;
        i
    };
    let owners: Vec<super::owners::OwnerInit> = created
        .iter()
        .map(|&(k, pos)| super::owners::OwnerInit { pos, init: owner_inits.get(&k).cloned().map(numbered), orphan: orphans.contains(&k) })
        .collect();
    let placed = super::owners::place_owners_with(&mut w, &proto, &owners, &mut |n| match created[n].0 {
        usize::MAX => UNLOGGED_OWNER_ID + n as i32,
        k => k as i32 + settings.first_id as i32,
    });
    // owners standing elsewhere in their block (the house owners on tile (3, 3))
    let at = t.owner_positions();
    for (n, id) in placed.iter().enumerate() {
        if owners[n].orphan {
            continue;
        }
        if let (Some(id), Some(&(x, y))) = (id, at.get(&created[n].0)) {
            if let ObjData::Actor(a) = &mut w.obj_mut(*id).data {
                a.base.pos.x = x as i16;
                a.base.pos.y = y as i16;
                a.f_3e = crate::map_size::coord_of(x);
                a.f_3f = crate::map_size::coord_of(y);
            }
        }
    }
    // the four HQ buildings' owners: `place_owners_with` leaves them out (their building's controller becomes the
    // gang's HQ runner), but the original only takes them off the owner list `+0x27C` - they stay in game list
    // `+0x24` (the retired objects, saved in chunk 15) at their standing position, with their `Actor_init` values and
    // the life state 3 (`Entity 0x7127B0` sets it for every class that leaves the world; emulated seed 1: four
    // objects, 62 saved leaves each; the build wrote 76 objects in chunk 15 against 80). The HQ pass's attitude
    // changes below reach them as they reach the other owners (their hostility differs by the drawn per-gang value).
    let mut retired: Vec<((i32, i32), ObjId)> = vec![];
    for &pos in &hq_buildings {
        let Some(&k) = last.get(&pos) else { continue };
        let at = at.get(&k).copied().unwrap_or(pos);
        let id = super::owners::retire_owner(&mut w, &proto, owner_inits.get(&k), k as i32, at);
        // the HQ pass's attitude changes are keyed by the building's tile, as `ctl`'s owners are
        retired.push((pos, id));
    }
    // run 34 B: the HQ pass's attitude changes (0x6579F4) on the owners, gang by gang: bands 0..10 set the
    // hostility to the drawn value (virtual +0x68, low byte) and the fear to hostility + base (0x5A42E0, clamped);
    // farther ones add 2 · band to the hostility (0x5A2B10, clamped). The attitude is not recomputed (EmuNewCity8
    // seed 2: probes on the three setters, owner 0 gets +42 / +48 / +26 / +64 from 0x657973).
    let by_tile: std::collections::HashMap<(i32, i32), ObjId> = created
        .iter()
        .zip(&placed)
        .zip(&owners)
        .filter(|(_, o)| !o.orphan)
        .filter_map(|(((_, pos), id), _)| id.map(|id| (*pos, id)))
        .chain(retired.iter().copied())
        .collect();
    for (g, gs) in gangs.iter().enumerate() {
        for a in &gs.attitudes {
            let Some(&id) = by_tile.get(&a.pos) else { continue };
            let ObjData::Actor(act) = &mut w.obj_mut(id).data else { continue };
            let (h, f) = (&mut act.hostility, &mut act.fear);
            if a.change < 0 {
                h[g] = (i32::from(h[g]) + 2 * -a.change).clamp(0, 255) as u8;
            } else {
                h[g] = a.change as u8;
                f[g] = (i32::from(h[g]) + a.base).clamp(0, 255) as u8;
            }
        }
    }
    let sites = super::owners::people_sites(&plan);
    // the stand-ins of the police chief and the FBI head take their people's ids (mayor + 1; + the policemen + 1)
    let chief_id = people.mayor.civilian.actor.id + 1;
    let fbi_id = chief_id + 1 + people.policemen.len() as i32;
    let stand_ins = super::people::place_site_people(&mut w, &proto, &sites, &people.mayor, &[chief_id, fbi_id]);
    // step 13's four type-0x23 groups (4 leaders of 8 members each at the block-7 sites): the original's first persons,
    // and their `Person_init` order serials are the city's first (0..35; run 83 n). They take no game draw, so placing
    // them here changes no step's draws.
    super::populate::place_groups(&mut w, &pop, &plan.blocks7, &people.groups);
    // step 15's civilians, step 16's court staff, the mayor and the four type-0x18s, in the order the emulated new
    // city's order serials show (civilians 36..2035, court staff 2036..2059, mayor 2060; the type-0x18s come later,
    // after the FBI): none of these placements draws, so the step draws keep their values (run 83 n)
    super::populate::place_civilians(&mut w, &pop, &people.civilians);
    super::populate::place_court_staff(&mut w, &pop, &people.judges, &people.attorneys);
    super::populate::place_mayor(&mut w, &pop, sites.mayor, &people.mayor);
    let mayor = w.lists.t20.take();

    // the police object and its 400 persons (step 17), the FBI head and his agents (step 16d), the four type-0x18s
    // and step 18's four gangs: the order serials of the emulated new city (`Person_init` 0x4A4380) put them in this
    // order and *before* `Population_week` — police object 2 061, its 400 persons 2 062..2 461, the FBI 2 462..2 562,
    // the type-0x18s 2 563..2 566, the gangs 2 567..2 570, the HQ pass's four lieutenants 2 571..2 574, then the
    // pool hoods from 2 575 (docs/newgame-compare.md 7). None of these placements draws, so every step's seed stays
    // where it was; only the serials move.
    //
    // the police object and its 400 persons, at the police HQ; the police *weekly* (its draws) stays after
    // `Population_week`, where the original runs it (step 22)
    let police = super::police::place_police(&mut w, &police_proto, &people.policemen_full, &people.chief, sites.chief);
    // the chief's own id (run 33 C; the template's otherwise)
    if let Some(a) = w.obj_mut(police).data.actor_mut() {
        a.game_id = chief_id as u32;
    }
    w.sync_game_id(police);
    // The chief replaces his stand-in even when construction was refused and there is no HQ to control. The original has
    // no stand-in: 0x56D040 puts the one chief at the stored position game `+0x23F0` (0x56D0DC, his vt `+4` at 0x56D135)
    // whatever is there, and only a kind-8 tile gets him as its controller (vt `+0x20` / `+0xAC`, 0x56D10E..0x56D12A).
    super::owners::set_person_controller(&mut w, sites.chief, police);
    if let Some(&s) = stand_ins.first() {
        w.remove_object(s);
    }
    // step 16d: the FBI head and his agents, replacing his stand-in as the FBI building's controller
    if super::populate::place_fbi(&mut w, &pop, sites.fbi_head, &people.fbi).is_some() {
        if let Some(&s) = stand_ins.get(1) {
            w.remove_object(s);
        }
    }
    // the four type-0x18s (the police stations' controllers; the emulated serials 2 563..2 566 put them after the
    // FBI's agents and before the gangs)
    super::populate::place_person18(&mut w, &pop, &sites.person18, &people.person18);
    // step 18's `Gang_init` 0x6CBE10 values: cash from game `+0x25C0`, the player records (names, sex / name group,
    // face; as `Gang_apply_leader` 0x669210, which also writes the short name of 0x46BB10). No draws depend on
    // them; the original applies them before the HQ pass, which reads none of them.
    let ai: Vec<bool> = (0..gangs.len()).map(|g| settings.is_ai(g)).collect();
    super::gangs::place_gangs(&mut w, &gang_proto, &people.gangs, &gangs, settings.money(), &people.profiles, &ai, clock);
    w.gang_difficulty = settings.gang_difficulty.clone();
    for (g, l) in settings.leaders.iter().enumerate() {
        if let Some(l) = l {
            crate::new_game::apply_leader(&mut w, g, l);
        }
    }
    // the HQ pass's own links (run 34 L, EmuNewCity8 s3e / fe4e maps and gang lists): the HQ centre (kind 2) is
    // controlled and owned by its gang, the HQ building owned by it (its controller, the HQ runner, comes with the
    // members); the gang's tile lists `+0x1DC` = [building], `+0x1FC` = [centre], `+0x21C` = [building], the claims
    // after it. The block presence of the HQ is set elsewhere (`HQ_PRESENCE`), so the links are written directly;
    // the territory bit of the HQ block (gang `+0x54C`, `BitGrid_set` 0x411E80 in the pass's `Tile_set_owner` /
    // `Tile_set_controller`) here (run 49 E2: without it EmuNewCity8 hum2's power shares differed, test
    // `run33_newcity::power_shares_and_portrait_base`).
    super::gangs::hq_links(&mut w, &gangs);
    for (g, gs) in gangs.iter().enumerate() {
        let Some(boss) = w.gangs.get(g).map(|s| s.boss) else { continue };
        if let ObjData::Gang(d) = &mut w.obj_mut(boss).data {
            crate::plans::gset(&mut d.grid_b, gs.site.centre.0 / 5, gs.site.centre.1 / 5);
        }
    }
    hq_centre_fields(&mut w, &gangs);
    // the HQ pass's business claims (game `+0x25C8 − 1` per gang)
    let claims = super::start::claim_businesses(&mut w, &gangs, settings.businesses() - 1);
    // the HQ pass's four lieutenants (step 20) take their `Person_init` order serials here, before `Population_week`
    // (emulated 2 571..2 574, the pool hoods follow at 2 575); their objects are made after it by
    // `populate::place_gang_members`, which receives these serials. Each is one serial, as `Person_init` takes one.
    let lieutenant_serials: [i16; 4] = std::array::from_fn(|_| {
        let s = w.order_serial;
        w.order_serial = s.wrapping_add(1);
        s
    });
    w.set_name_pool(&faces);
    w.game.city.g_16f4 = next_id as u32;
    w.rng.seed = rng.seed;

    // step 21
    let population = population_week(&mut w).map_err(BuildError::Population)?;

    // step 22: 4 x Gang_new_city_members 0x6CC190 (the start cars as objects; the members become objects at the end,
    // `populate::place_gang_members`)
    let mut kit = w.person_kit().ok_or(BuildError::NoAssets)?;
    let hq: Vec<(i32, i32)> = gangs.iter().map(|g| g.site.centre).collect();
    let mut start_cars: Vec<ObjId> = vec![];
    let members = {
        let mut pw = kit.person_world(&views);
        let mut rng = w.rng.clone();
        // the cars share the object serial (`g_16f4`) with the people's `next_id`
        let mut car = |g: usize, pw: &mut crate::person::PersonWorld, rng: &mut crate::rng::GameRng| {
            let gang = w.gangs.get(g)?.boss;
            std::mem::swap(&mut w.rng, rng);
            w.game.city.g_16f4 = *pw.next_id as u32;
            let made = super::week_tail::gang_start_car(&mut w, &car_proto, gang, hq[g]);
            *pw.next_id = w.game.city.g_16f4 as i32;
            std::mem::swap(&mut w.rng, rng);
            let (id, colour) = made?;
            start_cars.push(id);
            Some(colour)
        };
        let m = super::people::gang_members_n(
            &mut pw,
            &cg,
            &tables.constants,
            &ic,
            assets.nicknames,
            super::people::start_member_arg(settings.hoods()),
            gangs.len(),
            &mut rng,
            &mut car,
        );
        w.rng = rng;
        m
    };
    w.store_person_kit(&kit);
    // the end of each 0x6CC190: pistol stock = n, size, start explosives (no draws)
    super::gangs::apply_members(&mut w, super::people::start_member_arg(settings.hoods()), tables.constants.start_explosives);
    // ... and the members as objects, right after 0x6CC190's records and before `Type24_week`: their
    // `Person_init` serials are 2 705..2 724 in the emulated city (the lieutenants' serials were taken above)
    if let Some(m) = &members {
        super::populate::place_gang_members(&mut w, &pop, &gangs, m, &lieutenant_serials);
    }

    // Type24_week 0x6633F0 at week 0 with no informer: 3 x Type24_spawn 0x663480
    let (mut wait, mut weeks) = (0, 0);
    let n24 = crate::population::type24_week(w.lists.t24.len() as i32, 0, &mut wait, &mut weeks);
    let mut informers = vec![];
    for _ in 0..n24 {
        informers.push(w.spawn_informer().ok_or(BuildError::NoPrototype)?);
    }
    // 7 + 1 x Economy_week_drift 0x46EE80 (one draw per record of the drifting slots; the generator seed after
    // them is the `drift` checkpoint of run33_newcity `emulator_seed_goldens`, equal on every golden; the records
    // are [`super::template::fresh_business_records`])
    let seed_informers = w.rng.seed;
    super::template::fresh_business_records(&mut w, &tables.economics, t.supply().as_deref(), t.docks_cleared());
    // run 82 ak, FL3: on a large city the house record's capacities follow the houses built (the World's tables hold
    // the file's values)
    settings.size.fit_house_capacity(&mut w.game.economy, &w.tables.economics);
    for _ in 0..8 {
        w.economy_week_drift();
    }
    let seed_drift = w.rng.seed;
    // `Block_week` 0x5511A0 on every block (rows 0x6564D4..0x656512) reads the economy as the drifts leave it; it
    // runs on the World below, once the HQ runners (its controllers of the HQ buildings) are objects (run 34 T; the
    // runners are made after the police / FBI people for the order serials; run 34 Y: on a new city `Block_week`
    // draws nothing and shares no state with the steps in between, so the later place gives the same result,
    // `week_tail::block_weeks`)
    let economy_block_week = w.game.economy.clone();

    // `Block_week` per block and 0x48A960: no draws on seed 1. Then the police chief's weekly virtual `+0x50`
    // (row 0x65652B, 28 235 draws): first the policemen's weekly 0x516230 = `Civilian_week` 0x5D1EC0 (one entrance
    // draw each on seed 1: draws 1241347..1241746), then police code not ported here (0x574DF0 / 0x577450 /
    // 0x74A770 / 0x609550, `TODO`), then the FBI head's (row 0x65653D, 117). `TODO`: the policemen as objects;
    // here their `Civilian_week` runs on stand-in civilians at the police HQ with the init's home tile.
    // the mayor (game `+0x2A4`): `Police_allocate_patrols` reads his hostility / fear (`Mayor_patrols` 0x4C3190);
    w.lists.t20 = mayor;
    // (run 20: the mayor's human-gang adjustment `+0x6C(g, ∓0x40)` is part of `steps::mayor_init`, so
    // Population_week and the patrol allocation both see it, as in the original)
    // Step 1 of the police weekly 0x56D5E0 (no draws): every policeman's hostility drifts to
    // (3·own + police) / 4 (run 19: the emulator's pool at the sorts of 0x577450 carries these values).
    crate::police_week::police_hostility_drift(&mut w);
    let map = w.place_map_shared();
    // ... then the class's own squeal virtual `+0x78` (policeman 0x51B110 = hostility − fear + POLICE_SQUEAL_BASE,
    // detective 0x74A900 = hostility − fear − 6) and the end of `Civilian_week` (`+0x11` = 2, anim =
    // `Sprite_anim_index(+0x58, 2)`, `objects_week::week_anim`), as `police_week::policeman_weekly` does it. The build
    // ran the weekly with a squeal of 0 and no `week_anim`, so the stored attitude and the animation `+0x59` / `+0x11`
    // stayed 0 (measured: 1 008 + 259 + 259 leaves against the emulated seed-1 city).
    let actions = w.tables.actions.clone();
    for id in w.obj(police).child_list("type11").to_vec() {
        let ObjData::T11(mut p) = w.obj(id).data.clone() else { continue };
        let base = w.tables.constants.police_squeal_base;
        crate::objects_week::civilian_week_with(&mut p.base, &map, &mut w.rng, |_, h, f| i32::from(h) - i32::from(f) + base);
        crate::objects_week::week_anim(&mut p.base, &actions);
        w.obj_mut(id).data = ObjData::T11(p);
    }
    let seed_policemen = w.rng.seed;
    // then the rest of the police weekly as `week.rs` runs it: `Police_allocate_stations` 0x574DF0 (seed 1: 3 298
    // draws, emulator draws 1241747..1245044), the guards / patrols 0x575330 / 0x575F40 (no draws), 0x576B30,
    // 0x576F50 (16 squad cars, 32 draws), `Police_allocate_patrols` 0x577450 with `Patrol_start_pos` 0x74A770
    // Run 35 K3: the guards 0x575330 come before `Police_allocate_stations` (as `Police_week` 0x56D5E0 calls them,
    // `police_week::patrols_week_hooks`): the guards take the first pool policemen (emulator end-of-build dump of
    // the front end's city `nc34l/fe4`: list `+0x118` = 0x10A0..0x10A6, the stations' `+0x198` = 0x10AE..0x10BA).
    let mut stations = None;
    let mut seed_stations = 0;
    let mut seed_sweep = 0;
    let mut before_area = None;
    let fixes = crate::patrol::alloc::AllocFixes { gp5: false };
    let patrols = crate::police_week::patrols_week_hooks(
        &mut w,
        fixes,
        |w| {
            stations = crate::police_week::allocate_stations(w);
            seed_stations = w.rng.seed;
        },
        |w| {
            crate::police_week::assign_detectives(w);
            crate::police_week::sweep_squads(w);
            seed_sweep = w.rng.seed;
            before_area = Some(w.clone());
        },
    );
    // `Police_allocate_patrols` 0x577450 again on the World before the area step, with `Patrol_start_pos` reading
    // the tile kind through linked parts (`super::patrol_pos`; `patrol::point` reads the raw byte), and its objects
    // (run 35 K3, `super::patrols`).
    let mut area = None;
    if let Some(b) = before_area {
        w = b;
        // the gangs' block presence bytes `+0x6A + g` (`Tile_set_controller` 0x525710 counts the tiles a gang
        // controls per block): the HQ block of each gang, 4 (gang 0's byte on the emulator maps nc15 seed 1,
        // nc33c S2 / S6 / opp2, nc26m / nc29e set1, nc20e ai, nc32i real1; gangs 1..3 are not dumped, the HQ pass
        // runs the same code per gang).
        let bw = w.game.city.blocks_w as i32;
        for (g, gs) in gangs.iter().enumerate() {
            let (bx, by) = (gs.site.centre.0 / 5, gs.site.centre.1 / 5);
            if let Some(b) = w.game.city.blocks.get_mut((by * bw + bx) as usize) {
                // the claims' `Tile_set_owner` counts come on top (set1, businesses 5: the HQ block 4 and the four
                // claims 1 each on their blocks, test `new_city_settings::presence_bytes_set1`)
                b.v_6a[g] = b.v_6a[g].wrapping_add(HQ_PRESENCE);
            }
        }
        area = super::patrols::area_patrols(&mut w, fixes);
        // This second allocation is the final `Police_allocate_patrols` result for the generated HQ block presence;
        // the first full police-week pass ran before those four HQ counts were applied and was rolled back above.
        if let (Some(area), Some(police)) = (&area, w.lists.t21) {
            if let ObjData::T21(t) = &mut w.obj_mut(police).data {
                crate::police_week::write_area_counters(t, &area.per_gang);
            }
        }
    }
    // Row 0x65653D, the FBI head's weekly: first his agents' `Civilian_week` 0x5D1EC0 (one entrance draw
    // 0x609CF0 each on seed 1: emulator draws 1269582..1269681). `TODO`: the FBI (T22) and the agents as objects
    // (here stand-in civilians from the policeman prototype with the init's home tile), then `Fbi_investigations`
    // 0x4F5AE0 (17 draws), 4 x `Gang_week_update` 0x6CFB30 (4 each: the start car's `Car0D_week`), 0x46F070 (152).
    let map = w.place_map_shared();
    for ci in &people.agents {
        let mut c = police_proto.policeman.base.clone();
        super::police::apply_civilian(&mut c, ci, 0x13, sites.fbi_head);
        crate::objects_week::civilian_week_with(&mut c, &map, &mut w.rng, |_, _, _| 0);
    }
    let seed_agents = w.rng.seed;
    // the rest of the FBI weekly (`Fbi_investigations` 0x4F5AE0: the sweep over boss, second and HQ lieutenant of
    // each gang, the accountant check of each HQ), 4 x Gang_week_update (the start cars' weekly), then 0x46F070
    // (row 0x6565C3)
    let fbi = {
        use super::week_tail::{Runner, SweepPerson, LIEUTENANT_SKILLS as S};
        let mut sweep: [Vec<SweepPerson>; 4] = Default::default();
        for list in sweep.iter_mut() {
            // `Gang_list_people` 0x6D93B0: the members of 0x6CC190 (boss, second, the `n − 2` hoods) and the HQ
            // lieutenant; each new person (suspicion 0, `+0xA0` 0) takes one sweep draw
            let n = members.as_ref().map_or(0, |m| 2 + m[0].hoods.len()) + 1;
            list.resize(n, SweepPerson::default());
        }
        let runner = Runner { kind: 0x1C, skills: [S[3], S[4], S[9]], sums: (0, 0) };
        let runners: [Vec<Runner>; 4] = std::array::from_fn(|_| vec![runner]);
        super::week_tail::fbi_investigations_rest(&mut w.rng, people.fbi_b4, &mut sweep, &runners, [true; 4])
    };
    let car_weeks = super::week_tail::gang_start_car_weeks(&mut w, &start_cars);
    // `Business_tally_week` 0x669390 (row after 0x6608E0; no draws): the per-gang record counts the legend reads; it
    // runs again below once the HQ runners control their buildings (run 34 L: the residential record's run counts
    // `+0x70` = 1 per gang in the emulator). The power shares are calculated below once cash has been restored.
    crate::week::business_tally(&mut w);
    super::week_tail::capacity_shake(&mut w);
    // the tiles' location pieces for the street view (the generator keeps only the look records; no draws)
    let hq: Vec<((i32, i32), &crate::new_business::Look)> = gangs.iter().map(|g| (g.site.centre, &g.hq_look)).collect();
    super::save_city::fill_looks(&mut w.game.city, &views.looks(), &hq, &t.tile_looks(), seed);
    // (the police, the FBI, the type-0x18s and the gangs are placed above, before `Population_week`; the members of
    // 0x6CC190 right after it)
    // the rest of each `Gang_week_update` for 0x6CC190's members (run 33 C)
    let mut block_week = super::week_tail::BlockWeek::default();
    if let Some(m) = &members {
        // `Block_week` on every block (run 34 T; see `economy_block_week` above), then the rest of each
        // `Gang_week_update`: the HQ runner's `Gangster_week` 0x4C3AA0 books his `+0x134` into his `+0x138` and the
        // gang's `+0x4F0` (no skim), the wages and the finance close; then the cash goes back to its old value
        // (`Game_new_city` restores `+0x514`), the books and `+0x518` stay
        let bw = super::week_tail::block_weeks(&mut w, &economy_block_week);
        let difficulty = crate::week::difficulty(&w);
        let money = settings.money();
        // the cash `Gang_pay_wages` 0x6D3D20 of the week tail sees (money + the HQ's takings) and after the close
        let mut week_cash = vec![0; gangs.len()];
        let mut close_cash = vec![0; gangs.len()];
        for (g, gs) in gangs.iter().enumerate() {
            let takings = bw.takings.get(g).copied().unwrap_or_default();
            if let Some(r) = bw.runners.get(g).copied().flatten() {
                if let ObjData::T1C(h) = &mut w.obj_mut(r).data {
                    h.f_138 = h.f_134;
                    h.f_134 = 0;
                }
            }
            week_cash[g] = money.wrapping_add(takings.legal).wrapping_add(takings.illegal);
            let bill = super::people::start_wage_bill(&m[g], &gs.lieutenant, g);
            let r = super::week_tail::start_books(money, takings.legal, takings.illegal, bill, difficulty);
            close_cash[g] = r.books.cash;
            let Some(id) = w.gangs.get(g).map(|s| s.boss) else { continue };
            if let ObjData::Gang(d) = &mut w.obj_mut(id).data {
                d.cash = money as u32;
                d.legal_income = r.books.f_4f0 as u32;
                d.illegal_income = r.books.f_4f4 as u32;
                d.wages = r.books.f_4fc as u32;
                d.tax = r.tax as u32;
                d.tax_paid = r.tax_paid as u32;
                d.allowance = r.f_518 as u32;
            }
        }
        // the week tail's `Gang_pay_wages` 0x6D3D20 on the new members (run 34 L, EmuNewCity8 opp2 / s3 / opp3: a
        // half payment leaves the wage mode `+0x51C` = 1, every member's loyalty − 16 and hostility to the own gang
        // + 8): the World's wage step on the cash the week tail had, then the gang's cash and wages go back to the
        // books above (`Game_new_city` restores the cash; `+0x4FC` holds the payment already)
        for (g, &cash) in week_cash.iter().enumerate() {
            let Some(boss) = w.gangs.get(g).map(|s| s.boss) else { continue };
            let ObjData::Gang(d) = &mut w.obj_mut(boss).data else { continue };
            let kept = (d.cash, d.wages);
            d.cash = cash as u32;
            let paid = crate::hoods::gang_pay_wages(&mut w, boss);
            crate::gang_week_update::wage_hostility(&mut w, g, paid.hostility_delta);
            if let ObjData::Gang(d) = &mut w.obj_mut(boss).data {
                (d.cash, d.wages) = kept;
            }
        }
        // ... the gangs' hostility decay
        super::gangs::week_tail_attitudes(&mut w);
        // Game_new_city (0x654C50) restores each starting balance before PowerShare_week (0x6608E0).
        // Only the records below need the balance from the finance close.
        crate::week::power_share(&mut w);
        // ... the tally with the runners in place (no draws; capacity_shake does not read it)
        crate::week::business_tally(&mut w);
        // ... and its records `+0x4D4..+0x4E0` (`Gang_ctor` 0x6CAB20 zeroed them; run 34 L, EmuNewCity8 every set-up):
        // blocks with the gang's presence byte, size `+0x528`, `Gang_net_worth` 0x6DD2A0 on the cash after the
        // finance close, the week's income `+0x4F0 + +0x4F4`
        for (g, &cash) in close_cash.iter().enumerate() {
            let Some(boss) = w.gangs.get(g).map(|s| s.boss) else { continue };
            let blocks = w.game.city.blocks.iter().filter(|b| b.v_6a[w.gang_slot_index(g)] != 0).count() as i32;
            let ObjData::Gang(d) = &mut w.obj_mut(boss).data else { continue };
            let kept = d.cash;
            d.cash = cash as u32;
            // (`Gang_week_update` runs before the tally and `Economy_capacity_shake`)
            let net_worth = super::week_tail::with_economy(&mut w, &economy_block_week, |w| {
                // The same update sets each rival's attack choice (0x6DF4C0). It is not saved, so only the first
                // week of a generated city that has not been loaded again can show a missing one.
                crate::gang_week_update::intel_week(w, g);
                crate::gang_week_update::net_worth_record(w, g)
            });
            let ObjData::Gang(d) = &mut w.obj_mut(boss).data else { continue };
            d.cash = kept;
            let mut rec = crate::gang_week::Records::default();
            rec.update(blocks, d.size as i32, net_worth, d.legal_income as i32, d.illegal_income as i32);
            (d.f_4d0, d.record_blocks, d.record_size, d.record_net_worth, d.record_income) =
                (0, rec.blocks as u32, rec.size as u32, rec.f_4dc as u32, rec.income as u32);
        }
        block_week = bw;
    }
    // `Kind2_suspicion_reset` initializes each HQ centre's +0x44 from the crime table; the gang weekly then adds
    // its accountant's `+0x830` delta. The HQ centre fronts itself (kind 2), so the reset uses `Front::Other(2)`.
    hq_centre_suspicion(&mut w, &gangs);
    super::populate::place_birds(&mut w, &pop, &people.birds);
    // (the type-0x23 groups are placed above, before the civilians: `Person_init`'s order serials 0..35 are theirs
    // and the emulated new city has them first, run 83 n)
    // the trams and the start vehicles: ids `+0x80` right after Economy_new's owners (made before the people)
    let mut id = first_tram_id;
    super::populate::place_trams(&mut w, &pop, &trams, &mut id);
    let parts = assets.vehicle_parts.clone().unwrap_or_default();
    super::populate::place_start_vehicles(&mut w, &starts, &mut id, &|s| parts.get(usize::from(s)).copied().unwrap_or(0));
    super::populate::place_furniture(&mut w.game.city, &t.furniture(), assets.furniture_dirs.as_deref().unwrap_or(&[]));
    // the tiles' entity lists in creation order (run 33 C; the objects above were added after the week's)
    super::populate::join_tiles_in_creation_order(&mut w);
    owner_refs(&mut w);
    // Fan, more than four gangs (run 82 y): the people's bytes for gangs 4.. (no draws) and the blocks' protection
    // level `+0x79 + g` (2 for every gang, as the original's four)
    super::gangs::mirror_attitudes(&mut w);
    // The original's generated-city save starts with a fresh history: one current row, the older rows cleared. Keep
    // the extended-gang template path for Fan games; the original new-city rules cover up to four gangs.
    if w.gang_count() <= crate::gang_slots::ORIGINAL_GANGS {
        crate::week::new_city_history(&mut w);
    }
    // run 82 z: the report history in the save's columns (8 for 5..8 gangs; the template's four otherwise unchanged)
    let width = formats::save::gang_width_of(w.gang_count());
    w.game.report.block_20 = formats::save::report::block_20_for(&w.game.report.block_20, width).into_owned();
    // run 82 am: the template's history rows hold gangs 0..3 only (the week-1 point of the Graphs page was 25 % for
    // gangs 0..3 and 0 for gangs 4..7); gangs 4.. take the row of gang `g & 3` (the template's rows are the same for
    // every gang). Nothing for a game of up to four gangs.
    if w.gang_count() > crate::gang_slots::ORIGINAL_GANGS {
        let stride = 0x18 * width;
        let b = &mut w.game.report.block_20;
        for wk in 0..b.len() / stride {
            for g in crate::gang_slots::ORIGINAL_GANGS..w.gangs.len().min(width) {
                let (src, dst) = (wk * stride + 0x18 * (g & 3), wk * stride + 0x18 * g);
                b.copy_within(src..src + 0x18, dst);
            }
        }
    }
    // run 82 z: gangs 4..7 know their HQ building and its centre (`+0x28` bit g, `crate::gang_bits`; `apply_hq`)
    for (g, gs) in gangs.iter().enumerate().skip(crate::gang_slots::ORIGINAL_GANGS) {
        for (x, y) in [gs.site.centre, gs.site.building] {
            crate::gang_bits::mark_at(&mut w, x, y, g);
        }
    }
    for g in crate::gang_slots::ORIGINAL_GANGS..w.gang_count() {
        for b in &mut w.game.city.blocks {
            b.v_79[g] = 2;
        }
    }
    Ok(NewCity { world: w, plan, people, gangs, population, members, claims, informers, seed_informers, seed_drift, seed_policemen, stations, seed_stations, seed_sweep, patrols, area, seed_agents, fbi, car_weeks, start_cars, block_week })
}

/// The police people's (types 0x11 / 0x12) and the FBI people's (0x13 / 0x14) owner ref `+0x8C` (the police object
/// 0x21 / the FBI object 0x22, saved as its id; every one in the shipped saves has it). The build's people did not
/// get it: the original's loader then leaves `+0x8C` NULL, and `Detective_week` 0x7425E0 (route kind 0x0E: "is he
/// in his police's list `+0x138`") dissolves a patrol detective the port kept (run 34 Y2, new city seed 4 week end).
///
/// Also each gang's AI tree owner `tree.+0x4` (the gang itself; 0x6786E0 loads it as an id), unset by the build.
fn owner_refs(w: &mut World) {
    use crate::world::{Class, Link, Ref};
    for g in w.gangs.iter().map(|s| s.boss).collect::<Vec<_>>() {
        let o = w.obj_mut(g);
        if !o.links.iter().any(|l| l.field == "tree.+0x4") {
            o.links.push(Link { field: "tree.+0x4", at: [0; 3], target: Ref::To(g) });
        }
    }
    for (owner, classes) in [(w.lists.t21, [Class::T11, Class::T12]), (w.lists.t22, [Class::T13, Class::T14])] {
        let Some(owner) = owner else { continue };
        for i in 0..w.objects.len() {
            let id = ObjId(i as u32);
            if w.is_removed(id) || !classes.contains(&w.obj(id).class) {
                continue;
            }
            let o = w.obj_mut(id);
            if !o.links.iter().any(|l| l.field == "+0x8C") {
                o.links.push(Link { field: "+0x8C", at: [0; 3], target: Ref::To(owner) });
            }
        }
    }
}

/// The HQ centre's `TileKind2` fields of the HQ pass (`TileKind2_ctor` 0x6EC160, then `TileKind2_set_type`
/// 0x6EC500(10)): `+0x54` = 10 (the HQ: the building window's "Float" line and its runner, 0x6B10A0 shows the
/// gang's boss as running it only on a type-10 tile at the gang's `+0x2D0`), illegal record 10 `+0x6C` += 0x40,
/// `+0x48` = 1, `+0x5C` = the ctor's draw ([`GangStart::hq_b5c`]), `+0x5D` = 8, the position `+0x56` = the HQ
/// building with sub-position (48, 48) as in the shipped scenarios (Scene1..3: every HQ centre has type 10,
/// `+0x48` 1, `+0x5C` 80..120, `+0x56` (building, 48, 48)). Run 35 Y (owner report 2026-11-02): the new city's
/// HQ centres had type 0, so the HQ window showed the nobody-running-it line.
/// `+0x46` / `+0x5E` are the week tail's (`week_tail`), so they are left as they are.
fn hq_centre_suspicion(w: &mut World, gangs: &[GangStart]) {
    use formats::save::city::TileBody;
    for (g, gs) in gangs.iter().enumerate() {
        let reset = crate::illegal_suspicion::reset_value(&w.tables, 10, crate::illegal_suspicion::Front::Other(2));
        let Some(reset) = reset else { continue };
        let hidden_tax = w.gangs.get(g).and_then(|s| match &w.obj(s.boss).data {
            ObjData::Gang(d) => Some(d.hidden_tax.0.unwrap_or(0) as i32),
            _ => None,
        }).unwrap_or(0);
        let suspicion = reset.wrapping_add(crate::gang_week::kind2_byte_delta(hidden_tax));
        let (cx, cy) = gs.site.centre;
        let Some((bi, k)) = crate::building_window::tile_index(w, cx as i16, cy as i16) else { continue };
        match &mut w.game.city.blocks[bi].tiles[k].body {
            TileBody::Kind2 { k2, .. } | TileBody::Kind4 { k2, .. } => k2.b_44 = suspicion,
            _ => {}
        }
    }
}

fn hq_centre_fields(w: &mut World, gangs: &[GangStart]) {
    use formats::save::city::TileBody;
    for gs in gangs {
        let (cx, cy) = gs.site.centre;
        let Some((bi, k)) = crate::building_window::tile_index(w, cx as i16, cy as i16) else { continue };
        let TileBody::Kind2 { k2, .. } = &mut w.game.city.blocks[bi].tiles[k].body else { continue };
        k2.b_54 = 10;
        k2.v_48 = 1;
        k2.b_5c = gs.hq_b5c;
        k2.b_5d = 8;
        k2.rec_56.c = 48;
        k2.rec_56.d = 48;
        if let Some(r) = w.game.economy.illegal.get_mut(10) {
            r.u_6c = r.u_6c.wrapping_add(0x40);
        }
    }
}
