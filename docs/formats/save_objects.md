# Save chunks with object lists (5, 6–10, 12, 14, 15, 22)

Status: chunks 5, 6, 7, 8, 9, 10, 14, 15, 22 **exact on all 28 shipped files** (`formats::save::objects`, test
`object_chunks_parse`; read order checked read-by-read against the emulator logs of `save A` (loader
`0x657D90`) and `Scenarios\Scene1.dat` (loader `0x450F80`)). Scenario differences: see
[Scenario format](#scenario-format). Chunk 12 (references): **exact on all 28 files** (`formats::save::refs`,
`Save.refs`; read-by-read equal to the emulator log of `save A`), see [Chunk 12](#chunk-12-references).

The world is a set of C++ objects. Saving writes, per object, the class's own fields; loading creates the object
with its constructor and calls its **load method** (saved games: vtable slot `+0x14`, called by the loader
`0x657D90`; scenarios: slot `+0x20`, loader `0x450F80`). Every load method first calls the load method of its
base class, then reads its own fields. So all classes share leading field sequences, and the Rust types hold
their base class as `base` followed by their own fields in read order.

Notation below: `+x` = field offset in the game object; `S` = read into a temporary (bit fields, counts);
`List<T>` = `u32 n; n × T`; `Opt<T>` = `u32 present; if present != 0: T`; `RoadVehicle` = `u8 type` (0x0C truck /
0x0D car) followed by that vehicle (called `Office` in older notes). Field names `f_<offset>` in Rust = the object offset; their meanings, where known, are doc comments on the Rust fields (`formats::save::objects::person`: Gang, Actor, Person, Civilian, HoodBase, Hood, Type1A, CrimeEvent; sources: the loaders, `an analysis script` writer lists, docs/systems/*.md). Fields whose meaning is known are renamed (each keeps a doc line "Was `f_<offset>`."; done with `tools/rename_field.py` / a batch of it, 2026-10-23); the rest keep `f_<offset>`:

- Actor: `+0x18` `hostility`, `+0x1C` `fear`, `+0x20` `attitude`, `+0x3C` `face`, `+0x3D` `face_part`, `+0x40` `game_id`, `+0x44` `tick_counter`.
- Person: `+0x59` `anim`. Civilian: `+0x5C` `seen_by_gang`, `+0x6C` `street_kind`.
- HoodBase: `+0x70` `nickname`, `+0x7C` `suspicion`, `+0x7E` `wage_paid`, `+0x84` `flags`, `+0x9A` `wage_demanded`, `+0x9C` `loyalty`. Hood: `+0xC4` `weapon`.
- Type1A (accountant): `+0xB0` `tax_cut_history`, `+0xF0` `tax_cut_index`, `+0xF8` `keeps_cut`.
- CrimeEvent: `+0x06` `crime_type`, `+0x08` `event_id`, `+0x20` `owner`, `+0x24` `evidence`, `+0x28` `weeks_left`, `+0x40` `room`.
- Gang: `+0xF8` `gang_index`; stocks `+0x32C` `stock_weapon10`, `+0x330` `stock_weapon9`, `+0x334` `stock_weapon2`, `+0x338` `stock_weapon1`, `+0x33C` `stock_weapon3`, `+0x340` `stock_explosives`; `+0x4B4` `personality`, `+0x4BB` `stance`, `+0x4BF` `diplomacy_offer`, `+0x4C3` `last_stance`, `+0x4C7` `stance_weight`, `+0x4CB` `running_for_mayor`, `+0x4CD` `out_of_game`; records `+0x4D4` `record_blocks`, `+0x4D8` `record_size`, `+0x4DC` `record_net_worth`, `+0x4E0` `record_income`; `+0x4E8` `lawyer_weeks`; week money `+0x4F0` `legal_income`, `+0x4F4` `illegal_income`, `+0x4F8` `other_income`, `+0x4FC` `wages`, `+0x50C` `tax`, `+0x510` `tax_paid`, `+0x514` `cash`, `+0x518` `allowance`, `+0x51C` `wage_mode`; `+0x528` `size`, `+0x52C` `hostility_memory`, `+0x58C` `ai_wants_car`, `+0x594` `ai_power`, `+0x81E` `diplomacy_hostility`, `+0x828` `ai_hire_mask`, `+0x830` `hidden_tax`.
- TreeNodeRefs: `+0xC` `court_case`.

Not renamed (meaning `TODO(verify)` or unclear): e.g. Actor `+0x3E/+0x3F`, `+0x4C`; HoodBase `+0x98`, `+0x9D`, `+0xA8`; Gang `+0x2BC`, `+0x394`, `+0x490`, `+0x4CC`, `+0x4D0`, `+0x4EC`, `+0x500`, `+0x504`, `+0x508`, `+0x520`, `+0x524`, `+0x590`, `+0x82C`; vehicle / chunk / refs offsets. The `f_<offset>` mirror fields in `crates/sim` (`gang_week.rs`, `game_end.rs` …) are separate structs and were not touched.

## Chunk layouts

| Chunk | Contents (in order) |
|-------|--------------------|
| 5 | `List<u8 type (0x10/0x18) + person>` (game list `+0x04`); `List<type 0x24>` (`+0x144`); `List<Junction>` (`+0xC4`); `List<type 0x23>` (`+0x44`); `List<Hood 0x1D>` (`+0x64`); 2 × `List<u8 type (0x1A/0x1B/0x1D) + hood>`; `List<Type7219>`; `List<Actor 0x0F>`; `Opt<type 0x20>` (game `+0x2A4`, load = slot `+4`) |
| 22 | `List<type 0x15>`; `List<type 0x16>` |
| 15 | `List<u8 type + object>` (switch at `0x65BE0F`; types 1–3, 7, 8, 9, 0x0B–0x0D, 0x0F–0x16, 0x18–0x24; 0, 0x0E, 0x17 and others = load error); then `List<TextRecord>` (6 × `{u8 len; char[len]}` then `u32`; list at game `+0x25F0`) |
| 6 | `u8` → game `+0x505`; `u32` → game `+0x214`; 4 × `u8` (`0x46C4D0(i, v)`); `Gang`; `GangStats` (game `+0x84C4`) |
| 7, 8 | `Gang`; `GangStats` (game `+0x8550`, `+0x85DC`) |
| 9 | `Gang`; `GangStats` (game `+0x8668`); `u32` option flags (`0x482C50`: bit 0 → `+0x8C`, bits 1–6 → bytes `+0x92..+0x97`) |
| 10 | `Opt<type 0x22>` (game `+0x2A0`); `Opt<type 0x21>` (game `+0x29C`); both loaded through slot `+4` |
| 14 | 0x4D bytes → game `+0x24E6` (7 × 11-byte vehicle model templates: cars 0–2, truck, tram, train, carriage — [vehicles.md](../systems/vehicles.md)); type 0x09 train (always); `List<type 0x08>` trams; `List<type 0x0C>` free trucks; `List<type 0x0D>` free cars |
| 12 | references between objects, see below |

The loader sets the global `0x7C4750` (hours per day) to 720000 / ((12000 / 24) × 60) = **24** before loading;
type 0x1F uses it as an array length.

## Classes

Type id = byte `+0x0A` of the object = type byte in the lists. Types 0x08–0x0D are the **vehicles** (first read as
buildings; see [vehicles.md](../systems/vehicles.md) for the evidence). Constructor / vtable / size / load (slot `+0x14`) /
scenario load (slot `+0x20`).

| Type | Rust | Ctor | Vtable | Size | Load | Scen. load | Notes |
|------|------|------|--------|------|------|-----------|-------|
| 1–3 | `Entity` | 0x712580 | 0x7815A8 | 0x18 | 0x7126D0 | 0x44CB70 | plain map object |
| 6 | `Marker` | — | 0x780988 | 0x24 | 0x623EB0 | 0x447230 | chained, inside `Junction` |
| — | `Junction` | 0x6240C0 | 0x7809C8 | 0x34 | 0x624980 | 0x447300 | chunk 5 |
| — | `Type7219` | 0x7219F0 | — | 0x30 | 0x7227D0 (not virtual) | | chunk 5 |
| 7 | `Type07` | 0x43E100 | 0x77E3F8 | | 0x43E200 | 0x44FE20 | Entity + `u8 +18` (not in the shipped files) |
| 8 | `Tram` | 0x620D80 | 0x780930 | 0x188 | 0x620F30 | 0x450010 | vehicle: tram (street car, sprite 7) |
| 9 | `Train` | 0x52B230 | 0x77F858 | 0x194 | 0x52B570 | 0x44FED0 | vehicle: elevated train (sprite 15), owns 4 × type 0x0A |
| 0x0A | `TrainCarriage` | 0x725C50 | 0x7821F0 | 0x168 | 0x725D40 | 0x4456D0 | vehicle: train carriage (sprite 6) |
| 0x0B | `Vehicle0B` | 0x4A5050 | 0x77EAA0 | 0x164 | 0x4A5130 | 0x4501C0 | vehicle, unused (only the loaders construct it; none in the shipped files; BUGS.md GV1) |
| 0x0C | `Truck` | 0x605EB0 | 0x780728 | 0x164 | 0x606030 | 0x4501A0 | vehicle: truck (sprite 8/16/17/18 by `rand() & 3`; template game `+0x2507`) |
| 0x0D | `Car` | 0x5FA0D0 | 0x780560 | 0x168 | 0x5FA1D0 | 0x445680 | vehicle: car (kind 0 sedan sprite 9, 1 convertible 14, 2 police car 13; template `+0x24E6 + 11 × kind`) |
| 0x0F | `Actor` | 0x5A1580 | 0x780118 | 0x54 | 0x5A3140 | 0x44CC60 | moving object |
| 0x10 | `Civilian` | 0x5D1D20 | 0x7803C0 | 0x70 | 0x5D20C0 | 0x44CF30 | base of all people |
| 0x11 | `Type11` | 0x5160D0 | 0x77F530 | 0x98 | 0x5194B0 | 0x44D2B0 | policeman? `TODO(verify)` |
| 0x12 | `Type12` | 0x742380 | 0x782360 | 0xCC | 0x748140 | 0x44F7A0 | crime investigator (EventLog strings) |
| 0x13 | `Type13` | 0x4252E0 | 0x77E000 | 0x94 | 0x427A00 | 0x4465C0 | FBI agent? `TODO(verify)` |
| 0x14 | `Type14` | 0x580100 | 0x77FD68 | 0xC8 | 0x585170 | 0x446E00 | leads type 0x13 |
| 0x15 | `Type15` | 0x486F90 | 0x77E6F8 | 0x84 | 0x487060 | 0x44A6C0 | chunk 22 |
| 0x16 | `Type16` | 0x4FBC70 | 0x77F400 | 0x84 | 0x4FBD40 | 0x444E70 | chunk 22 |
| 0x18 | `Type18` | 0x468AB0 | 0x77E5B8 | 0x8C | 0x468BE0 | 0x44FBD0 | chunk 5 |
| 0x19 | `Type19` | 0x702640 | 0x781E58 | 0x7C | 0x7028C0 | 0x44FCB0 | |
| 0x1A | `Type1A` | 0x4BED80 | 0x77EC80 | 0x110 | 0x4BF2A0 | 0x444C30 | hood class |
| 0x1B | `Type1B` | 0x75C450 | 0x782568 | 0x128 | 0x75CB60 | 0x44A790 | hood class |
| 0x1C | `Type1C` | 0x4C3760 | 0x77EF60 | 0x160 | 0x4D7D40 | 0x449040 | hood with a garage and hoods |
| 0x1D | `Hood` | 0x6F1AC0 | 0x781878 | 0xCC | 0x6F7D50 | 0x449F00 | skills `+0xAC` |
| 0x1E | `Gang` | 0x6CAB20 | 0x781428 | 0x844 | 0x6CCD60 | 0x4474A0 | gang boss (names `+0x7F4`) |
| 0x1F | `Type1F` | 0x48C950 | 0x77E848 | 0x284 | 0x497A30 | 0x44AFB0 | |
| 0x20 | `Type20` | 0x4C2E20 | 0x77EF30 | 0xBC | slot `+4` 0x4C2F50 | | `Garage` + Civilian at `+0x48` |
| 0x21 | `Type21` | 0x56BCD0 | 0x77FD50 | 0xEFC | slot `+4` 0x56E770 | | police department? crime events |
| 0x22 | `Type22` | 0x4F36C0 | 0x77F3C8 | 0x1A8 | slot `+4` 0x4F4DD0 | | FBI (string "FBI suspicion …" in 0x4F5860) |
| 0x23 | `Type23` | 0x6EF0A0 | 0x781748 | 0xD8 | 0x6EF380 | 0x446210 | leads type 0x19 |
| 0x24 | `Type24` | 0x630B30 | 0x780D28 | 0xB0 | 0x630D80 | 0x444940 | |

Base classes without own type id: Person (ctor 0x4A4270, load 0x4A44A0), HoodBase (ctor 0x460120, load
0x460BD0), Vehicle (ctor 0x60FCA0, vtable 0x780780, load 0x610430; called "Building" in older notes), Garage (ctor
0x5F1960, load 0x5F1AF0; called "Properties" in older notes), Route (ctor
0x568670, vtable 0x77FC14, load 0x5687E0).

## Field layouts (saved games)

Read order; offsets are object offsets.

- **Pos** `0x6062F0`: `i16 x, i16 y, u8, u8`.
- **BitGrid** `0x4120B0`: `u32 w (+4), u32 h (+8), u32 n (+C), u8[n]` (same function as chunk 4's name bitmaps).
- **Entity** `0x7126D0`: `u8 +0E, u8 +10, u8 +0F, u16 +0C, u8 +11, u8 +0A type, Pos +04`.
- **Actor** `0x5A3140`: Entity; `u8 +44; u32 +18, +1C, +20; u8 +3C, +3D; u32 +40; u8 +3E, +3F`; 13 × `u8` S
  (bit fields `+24`, `+28`); `u8 +4C`; `u8` S (bits 27–29 of `+24`).
- **Person** `0x4A44A0`: Actor; `u8 +58, +59`; `Opt<Route>` (`+54`).
- **Route** (0x70 bytes): **RouteHead** `0x566C60` = 2 × `u8` S (bits `+0C`), `i16 +04, +06`, `i16` → global
  `0x79D59C`, `i16 +08`, `u8 +10, +11`, `u32 +20`, `u8 +24, +49, +48, +12`, BitGrid `+28`, BitGrid `+38`,
  Pos `+14`, Pos `+4A`; then **steps** `0x563230`: `i16 n` (`+58`), n × Step.
- **Step** `0x562020` (0x28 bytes): `u8 kind (+5)`; by kind: 1/0x0C/0x0F `u16 +8, u8 +A`; 2 `u8 +8,+9,+10,+11, Pos`;
  3 `u8 +C,+D, Pos`; 4/0x0E `u8 +8,+9,+A`; 5 `u8 +C,+D,+E`; 6 `u8 S, u8 +1C, Pos, steps` (nested list);
  7 `u8 +8,+9`; 8 `Pos, u8 +E,+F,+10`; 9 `u8 +C,+D`; 10 `u8 +C,+D,+E,+16, Pos`; 0x0B `u8 +C,+D,+E,+F`;
  0x0D `u8 +C,+D, S, +E, S, S, +F, S`; other kinds nothing; then always `u8 +4`.
- **Route list** `0x569300`: `List<Route>`.
- **Civilian** `0x5D20C0`: Person; `u32 +5C; u8 +6C, +60`; 12 × `u8` S (bit field `+64`).
- **0x18** `0x468BE0`: Civilian; Pos `+70`; BitGrid `+78`; `u32 +88`.
- **0x15** `0x487060`: Civilian; `u8[16] +70`; `u8 +80`. **0x16** `0x4FBD40`: Civilian; `u8 +70`; `u8[16] +74`.
- **0x11** `0x5194B0`: Civilian; `u8 +70..+73`; route list; `u8` S (bits 0–6 of `+90`).
- **0x12** `0x748140`: 0x11; `List<0x11>` (`+98`); `Opt<RoadVehicle>` (`+B8`, his car).
- **0x13** `0x427A00`: Civilian; `u8 +70..+73`; 3 × `u8` S (bit field `+90`); route list.
- **0x14** `0x585170`: 0x13; `List<0x13>` (`+94`); `Opt<RoadVehicle>` (`+B4`, his car).
- **0x19** `0x7028C0`: Civilian only. **0x23** `0x6EF380`: 0x19; BitGrid; Pos; `List<0x19>` (`+7C`); `u32 +D2`.
- **0x24** `0x630D80`: Civilian; `u32` S (low 16 bits → `+90`, bits 16–23 → `+99`); `u32 +94`; `u8 +98`; 4 × Pos; `u8 +9A`.
- **HoodBase** `0x460BD0`: Civilian; `u8` S (bits 0–4 of `+A0`); `u8 +70`; `u16 +7C, +7E`; `u32 +84`;
  `u8 +80` intelligence; `u8 +98`; `u16 +9A`; `u8 +9C, +9D, +A8`; route list.
- **Hood 0x1D** `0x6F7D50`: HoodBase; `u8[10] +AC` skills (docs/BUGS.md G1 order); `u8` S (bit 0 of `+B8`); `u8` S;
  `u8 +C4`; `u16 +C6, +C8`.
- **Garage** `0x5F1AF0` (at `+0xCC` in 0x1C, at `+0` in 0x20–0x22, in the gang): `u8 +4`; `List<0x0D>`;
  `List<0x0C>`.
- **0x1C** `0x4D7D40`: Garage; Hood; `u32 +134, +138, +13C`; `List<Hood>` (`+114`); route list; `u8` S.
- **0x1F** `0x497A30`: 0x1C; `u32 n (+240)`; `u32 +244`; n × slot {24 × `Opt<u32>` (one per hour), `Opt<u32>`,
  `u8`, Pos}; `u8 +178, +179`; `u32 +174, +184, +188, +18C, +190, +194, +198, +19C, +27C`; BitGrid;
  `u32 n; u8[n]` (`+160`); 2 × `List<Plan>` (`+200`, `+258`; Plan = RouteHead + 6 × `u32`); 2 × `List<Hood>`;
  `List<0x1C>`; `List<RoadVehicle>`; `u32 +17C, +180`; `u32` → global `0x79BE28`.
- **0x1A** `0x4BF2A0`: HoodBase; `u8[64] +B0`; `u8 +F0`; `u32 +10C`; `u8 +F8`; route list (`+FC`); `Opt<RoadVehicle>` (`+AC`).
- **0x1B** `0x75CB60`: HoodBase; `u32 +120, +124`; `List<{u32 +50; RouteHead}>`; `List<{u32 +0; u32 +8}>`;
  route list; `Opt<RoadVehicle>` (`+EC`).
- **Gang 0x1E** `0x6CCD60`: `char[14]` first name `+7F4`, second name `+802`, nickname `+810`; Pos `+2D0`, `+2D6`;
  `u8[0xF4] +394`; `u32 +32C..+340` (6); `u8 +51C`; `u32 +58C, +590`; `u8 +4CB, +4CC, +4CD`;
  `u32 +4D0, +4D4, +4D8, +4DC, +4E0, +830, +4EC, +4E8`; `u8[16] +594`; `Opt<0x1A>` (`+488`); `Opt<0x1B>` (`+48C`);
  `u32 +490, +4BB, +4BF, +4C3, +4C7`; `u8 +4B4..+4BA`; `u32 +514, +518, +528`; `u8[16] +52C`;
  `u32 +81E, +4F0, +4F4, +4F8, +4FC, +500, +508, +50C, +510, +504, +82C, +520, +524, +824, +828`; 3 × BitGrid;
  `List<u8[8]>` (`+494`); `u8[20] +2BC`; Garage; HoodBase; `u8 +F8`; `List<0x1F>` (`+104`); `List<0x1F>` (`+124`);
  `List<0x1C>` (`+1C4`); `List<Hood>` (`+144`); `List<Hood>`; `List<u8 type (0x1A/1B/1C/1D/1F) + hood>`;
  `List<RoadVehicle>` (`+19C`, the gang's vehicles); `List<u32>`; `List<GangPath>` (`0x4A7080`: `u32 +4C, +50; u8 +54; u32 +08; u8 +55; List<Pos>`);
  tree `0x6784C0` = `Opt<node>` + `u8[61] +350` + `u32 +34C`, node `0x674960` = `u32 +1C, +18, +04; u8 +44, +46, +40;
  u8[8] +08; u8 n (+45); n × node`.
- **GangStats** `0x419B30`: 26 × `u32`; `List<Delivery>` (`0x419530`: RoadVehicle; `u8` S bits `+4`; `u8 +8, +9, +A, +B, +C`) — the
  goods deliveries of the gang's goods ledger ([goods.md](../systems/goods.md); called `Holding` in older notes).
- **0x20** `0x4C2F50`: Garage; Civilian; `u32 +B8`.
- **CrimeEvent** `0x723100` (0x48 bytes, ctor 0x722D80; state machine 0x723FC0): Pos; `u8 +6`; `u32 +8`; 3 × `u8` S
  (bit field `+14`, state = bits 0–4); `u32 +24`; `u8 +28`; `u32 +20`; `u8 +7`; `u8 +40`.
- **0x21** `0x56E770`: Garage; Civilian; Pos; `u8[16] +ED8`; `List<CrimeEvent>`; 5 × `List<0x12>`; `List<0x11>`;
  `List<RoadVehicle>`; 24 × `List<{u8 +0; u32 +28; u32 +4; Pos}>`.
- **0x22** `0x4F4DD0`: Garage; Civilian; Pos; `u32 +15E, +162, +166`; `u8[16] +190`; `u8[32] +170`; `u32 +16C`;
  `List<CrimeEvent>`; `List<0x14>`; `List<0x13>`; `List<RoadVehicle>`.
- **Marker** `0x623EB0`: Entity; `u32 +1C, +20`; `Opt<Marker>` (`+18`). **Junction** (0x34): Entity; `u32 +1C, +20`;
  `Opt<Marker>`; `u32 +24, +28`; `Opt<Marker>`; `Opt<Marker>`.
- **Type7219** `0x7227D0`: Entity; `u16 +1A, +1C`; `u8 +18, +1E`; `u32 +24, +20`.
- **Vehicle** `0x610430`: Entity; `u8 +48..+50` (9); `u8` S; `i16 +58, +5A, +5C`; `u8 +5E`; `u8` S; `u32 +64..+80` (8);
  12 × tile {`u8 x, u8 y`, 2 × `u8` S}; `u32 +128`; `u8 n (+18)`; `u8[n] +1C`; `u8[n] +20`; `u8 +24`; Pos;
  `u8` flag, if non-zero sign `0x5F7BD0` (`u8 kind; kind 2: Pos, 2 × u8 S`); `u8` S (bits `+140`); `u8 +144`;
  `List<Spot>` (`0x5F5EF0`/`0x5F2340`: Pos, `u8 kind, u8 +A, u8 +B, u32 +C`, kind 0/2: `u8 +8, +9`, kind 1:
  `u16 +8`); `u8` S (bits `+158`).
- **0x08** `0x620F30`: Vehicle (template `+120` = game `+0x2512`); `u8 +184`. **0x0A** template = game `+0x2528`. **0x0A**, **0x0B**, **0x0C**: Vehicle only. **0x0D**: `u8 +164` kind
  first, then Vehicle. **0x09** `0x52B570`: Vehicle; `u32 +164, +168, +16C`; `u16 +170, +172`;
  `u8 +174, +175, +176`; `u32 +178, +17C`; `u8 +190`; 4 × 0x0A (`+180`).

## Scenario format

The 20 shipped scenarios (version `V1.0b1…` in chunk 24, `save::header::Layout::Scenario`) are loaded by
`0x450F80`, which calls slot `+0x20` of every class (column "Scen. load"; for types 0x20–0x22 slot `+0xC`).
Saved games and tutorials use `0x657D90` / slot `+0x14`. The scenario layout is the same except
(Rust: `Format::Scenario`, fields `SaveOnly<…>`, `Wide`):

- **Actor**: 12 bit-field bytes instead of 13 (`TODO(verify)` which one is missing).
- **RouteHead**: `+0x20` is a `u16` (saved games: `u32`).
- **0x24**: no `u8 +9A` (the scenario loader `0x444940` instead sets `+0x99` from `rand()`).
- **Chunk 5**: only one mixed hood list (saved games: two).
- **Gang**: no `u8 +51C`, no `u32 +830`.
- **Chunk 9**: no trailing option-flags `u32`.
- **0x21**: four lists of type 0x12 instead of five.

## Chunk 12: references

Status: **exact on all 28 shipped files** (`formats::save::refs`, `Save.refs`; tests `every_state_file_parses`,
`refs::tests::known_values`). On `save A` all 61 538 reads have the same chunk offsets as the emulated real
loader (ignored test `refs::tests::compare_with_emulator`, log `the decoded output`). The scenario layout
is checked by exact consumption only (no emulator log reaches chunk 12 of a scenario).

When every object exists, the loader walks the game's object lists **in memory** and lets each object read the ids
of the objects it points to; the ids become pointers through `0x664E30` (a few fields use other lookups, noted
below). Saved games and tutorials: `0x65EBC0`, per object vtable slot **`+0x18`**; scenarios: `0x432780`, slot
**`+0x28`**. The chunk has no type bytes or counts for the objects themselves: its layout follows the lists that
the other chunks filled, so `refs::parse` takes the parsed `GameState` and `Objects`.

Notation: `Opt` = `u32 present; if present != 0: u32 id`; `Ids` = `i32 n; n × u32 id` (n ≤ 0 reads nothing);
`Tiles` = `i32 n; n × {u8 x; u8 y}` (map tile coordinates). Offsets are fields of the object that receives
the value.

### Which list holds what

Every game list is a linked list (head, tail, cursor, count, free list; 0x1C bytes) filled by "append if not yet
present", so its order is the load order. The loader puts the objects in:

| Game list | Filled from | How (saved-game loader `0x657D90`) |
|-----------|-------------|---------------------------|
| `+0x04` | chunk 5 residents (0x10 / 0x18) | inline append |
| `+0x144` | chunk 5 type 0x24 | inline append |
| `+0xC4` | chunk 5 junctions | inline append |
| `+0x44` | chunk 5 type 0x23 | inline append |
| `+0x64` | chunk 5 hoods (0x1D) | inline append |
| `+0x124`, `+0x1A4` | chunk 5 mixed hood lists 1 and 2 | inline append |
| `+0x23CC` | chunk 5 `Type7219` | inline append |
| `+0x27C` | chunk 5 actors (0x0F) | inline append |
| `+0x2A4` | chunk 5 type 0x20 | pointer |
| `+0xE4`, `+0x104` | chunk 22 type 0x15, type 0x16 | `0x45F370`, `0x45F670` (calls at `0x65BCEB`, `0x65BD78`) |
| `+0x24` | **all** objects of chunk 15 | `0x45ED70` (call at `0x65C44D`) |
| `+0x1FC … +0x208` | the gangs of chunks 6–9 | pointers |
| `+0x2A0`, `+0x29C` | chunk 10 type 0x22, type 0x21 | pointers |
| `+0x218` | chunk 14 type 0x09 | pointer |
| `+0x21C`, `+0x23C`, `+0x25C` | chunk 14 types 0x08, 0x0C, 0x0D | `0x435ED0`, `0x422100`, `0x421E00` |

Objects nested in other objects (a gang's hoods, a hood's car …) are not in these lists; their owner's
method handles them, in the owner's load order.

### Walk order

1. The map: blocks row by row (`G+0x00`, `+0x2CC` rows × `+0x2C8` columns); per block (`0x54F610`) the 25 tile
   pointers in slot order — slot `s` holds file tile `5·(s mod 5) + s div 5` — calling the tile's slot `+0x10`
   (scenarios `+0x7C`). Tile kinds 0 and 12/13 read nothing; all building tiles (kinds 1–10) read
   `Opt → +0x2C; Opt → +0x30` (`0x524500`, scenarios `0x42E520`).
2. Lists `+0x04`, `+0x144`, `+0xC4`, `+0x27C`, `+0xE4`, `+0x104`, `+0x44`, `+0x64`, `+0x124`, `+0x1A4` (saved
   games only), then `+0x24` — only its objects with type > 0x0E.
3. For each gang 0–3: the gang, then its statistics block (`0x41A150` on game `+0x84A4 + 0x8C·i`): the vehicle of
   each goods delivery, then `Opt → +0x88` of the block.
4. Type 0x22 (`+0x2A0`), 0x21 (`+0x29C`), 0x20 (`+0x2A4`) if present, each through its civilian part at `+0x48`.
5. `+0x218` (type 0x09), lists `+0x21C`, `+0x23C`, `+0x25C`.
6. The last-week report (chunk 18, `0x437A20`): per entry (list `+0x43C`, load order) `u32 kind` (equal to the
   entry's kind) and by kind: 0, 4, 7 → `Opt` (the report object's route head, `0x567150`); 2 → `Opt` only if
   the entry has its object; 1, 10, 11, 20 → `u32 id → +8`; 9 → `u32` (lookup `0x666B80`); 19 → 2 × `u32`;
   other kinds ≤ 21 nothing; > 21 = load error. (The scenario method `0x42DF00` has another kind table; no
   shipped scenario has entries.)
7. `u32 n; n × u32 id` → the six slots at `G+0x1E4` (count `G+0x2EE4`).
8. The list `+0x2A8` of chunk 20 (`0x5216E0`; empty in every file): per marker 2 × `Ids` (its lists `+0x28`, `+0x48`).
   The writer 0x5215D0 leaves both counts out (BUGS.md GZ3).
9. List `+0x23CC` (`Type7219`, `0x7228C0`): `Opt → +0x28`.
10. Game `+0x2554` (chunk 23's object; `0x4BBEA0`, scenarios `0x42E150`): 6 × `Opt` → `+0xC, +0x10, +0x14 … +0x20`.
11. The present slots of `G+0x6F78` (chunk 2, `0x47C720`): `Opt → +0x18; Opt → +0x1C`.
12. Per player i (game `+0x2E0 + 0x44·i`): 4 × `Ids`.

### Per class (saved / scenario method)

| Class | Methods | Reads |
|-------|---------|-------|
| Entity, Marker, Junction, types 1–9, 0x0B–0x0D as map objects | `0x712790` | nothing |
| Actor 0x0F | `0x5A3680` / `0x430E80` | `Opt → +0x48`; `u8 b` (bits 5–6 of `+0x28`); `(b & 3) × u32 id → +0x2C…` |
| Person | `0x4A4570` | Actor; if the person has a route (`+0x54`): Route |
| Route | `0x568BE0` | per top-level step of kind 3, 5, 6, 10, 11, 13 (→ `+8`) or 12, 15 (→ `+0xC`): `Opt` (`0x562490` / `0x42F820`); then `Opt → +0x1C` |
| Route list | `0x569500` | Route per element |
| Civilian (0x10, 0x15, 0x16, 0x18, 0x24, civ part of 0x20) | `0x5D2500` / `0x430F60` | Person; `Opt → +0x68` (lookup `0x665660`) |
| 0x11, 0x13 | `0x5196F0`, `0x427C50` / `0x431040`, `0x42EB80` | Civilian; route list `+0x78`; `Opt → +0x88`; `Opt → +0x8C` |
| 0x12, 0x14 | `0x748740`, `0x585770` / `0x4320F0`, `0x42EF30` | 0x11 / 0x13; its members; `Opt`; its car (Vehicle) if any; `Opt` (lookup in the police `0x5785E0` / FBI `0x4F79D0`) |
| 0x19 | `0x7028E0` / `0x4321E0` | Civilian; `Opt → +0x70` (**scenarios: plain `u32 id`**) |
| 0x23 | `0x6EF7F0` / `0x42E9F0` | Civilian; its 0x19 members; `i32 n; n × {u32 which; u32 id}` (which 0 = police event, else FBI) |
| Hood base | `0x460E20` / `0x42FC50` | Civilian; route list `+0x88`; `Opt → +0x74`; `Opt → +0x78`; `Opt → +0xA4` |
| Hood 0x1D | `0x6F7ED0` / `0x42FB90` | Hood base; `Opt → +0xBC`; `Opt → +0xC0` |
| 0x1A | `0x4BF4E0` / `0x42E3B0` | Hood base; route list `+0xFC`; `Opt → +0xF4` |
| 0x1B | `0x75D0F0` / `0x4301C0` | Hood base; `Ids → +0xAC`; per `items` element `Opt`; per `pairs` element `u32 id`; route list `+0x110` |
| 0x1C | `0x4D8340` / `0x42F6F0` | Hood; its hoods (`+0x114`); `Opt → +0x154`; route list `+0x140` |
| 0x1F | `0x499070` / `0x430470` | 0x1C; per plan of list `+0x200`: 3 × `Opt`; per plan of `+0x258`: 2 × `Opt`; per `+0x248` slot: 2 × `Opt`; lists `+0x1A0`, `+0x1E0` (hoods), `+0x1C0` (0x1C), `+0x220` (vehicles) |
| Gang 0x1E | `0x6CF120` / `0x42F040` | Hood base; `Tiles → +0x1DC`; `Tiles → +0x1FC`; `Tiles → +0x21C`; the 0x1A / 0x1B at `+0x488` / `+0x48C` if present; lists `+0xFC`, `+0x11C` (0x1F), `+0x1BC` (0x1C), `+0x13C`, `+0x15C` (hoods), `+0x27C` (mixed), `+0x19C` (vehicles); per path (`+0x17C`, `0x4A7490`): `Opt`, `Ids`; the tree (`+0x344`, `0x6786E0`): `Opt`, root node if any; `Tiles → +0x23C`; `Tiles → +0x25C` |
| Tree node | `0x674C80` / `0x42DA80` | `Opt → +0x10`; its children (recursively); `Ids → +0x20`; if `f_04 == 0x24`: `Opt → +8`; if `f_04 == 0x28` (**saved games only**): `Opt → +0xC` (court case) |
| Vehicle 0x08–0x0D | `0x610BB0` / `0x43236F` | `Ids → +0x28`; `Opt → +0x134`; `Opt → +0x138`; `Opt → +0x148` |
| Crime event | `0x723300` / `0x42E5D0` | `Opt → +0x2C`; `Opt → +0x30`; `Opt → +0x34`; `u8 n`, n × `{u8; u32 (ignored); u32 id}`; `Opt → +0x44`; `u8 n`, n × `u32 id`; `u8 n`, n × `{u8; u32; u32 id}` |
| 0x21 | `0x571D90` / `0x431270` | Civilian; events; the 0x12 lists (5 / 4); the 0x11 list; `Ids → +0x70`; vehicles; 80 × `Ids` (10 × 8); per element of the 24 item lists: `Ids` |
| 0x22 | `0x4F5550` / `0x42EDB0` | Civilian; events; 0x14 list; 0x13 list; `Ids → +0xB0`; vehicles |

### Scenario differences (`0x432780`, slot `+0x28`)

- No second mixed hood list (the scenario chunk 5 has only one).
- Type 0x19: the `+0x70` id has no present flag (exercised: every scenario has 32 such people).
- Tree nodes: no court-case reference for `f_04 == 0x28` (no shipped file has such a node).
- Report entries: another kind table (not implemented; no scenario has entries).
