# Mod layer: person-data inventory (street actors)

Status: **inventory only** — this page says what the runtime street-actor projection actually carries,
per field, so a unit-info mod shows only carried, checked fields. Counts, ids and addresses only
(no game names, values, person names, save names). "Not carried" means the field is not in the
projection and must not be displayed or promised. "Unknown" means the field exists somewhere but its
meaning has not been decoded, so it must not be displayed.

## 0. The projection

The street view does not read the sim's object structs directly when it draws. It builds one flat,
copied record per drawable object, `crates/game/src/street.rs`:

- `street::Drawable` — the per-object record (built by `street::object_drawable` and
  `street::bird_follower` from `sim::world::World` objects).
- `street::Objects` — `all: Vec<Drawable>` plus tile lists.

A drawable object is one of: a person with an actor part and not retired, a road / rail vehicle
(classes 0x08..0x0E), a projectile (class 5), or a bird flock leader / follower (class 6). An actor
with life state 3 is dropped by `object_drawable`. The fields below are what `Drawable` carries; the
"source" column names the `sim` / `formats` struct and field it is copied from.

`Drawable` is the natural source for the mod `WorldSnapshot` (docs/mods-design.md §5): it is already
an immutable, copied, display-only projection with no path back into mutable sim state.

## 1. What a street actor carries

| Concern | `Drawable` field | Source (struct.field) | Status |
|---|---|---|---|
| Position (tile + sub-tile) | `x`, `y`, `sub_x`, `sub_y` | `formats::save::objects::Pos` (`Entity.pos`: `x` i16, `y` i16, `f_4` u8, `f_5` u8) via `ObjData::entity()` | carried |
| Kind / class | `class` | `Entity.kind` (the object's type byte, game `+0x0A`) | carried |
| Facing | `dir`, `dir2` | `Entity.f_0e`, `Entity.f_10` (second facing for the flipped view) | carried |
| Animation frame | `frame` | `Entity.f_0f` | carried |
| Action byte | `f11` | `Entity.f_11` | carried |
| Animation (people) | `anim` | `Person.anim` (via `Civilian.base.anim`) | carried |
| Sprite look / type | `f0c` | `Entity.f_0c` | carried |
| Life state | `f24` (i32); `Drawable::life()` = bits 27..29 | `Actor.bits_24b` (bits 27..29 of `+0x24`), via `street::actor_word24` | carried (raw bits; the projection only uses "state 3 = drop" and 0 = alive) |
| Game id | `f40` | `ObjData::game_id()` (`Actor.game_id` `+0x40`; vehicles `+0x80`; crime events `+0x08`) | carried |
| Object id (the key the street view uses) | `thing` (`Thing::Obj(ObjId)`) | `sim::world::ObjId`; the id the street view's click selection (`street_orders::Orders::sel`) and its person hit test (0x5C6010) hold | carried into the snapshot as `ActorSnapshot::obj_id`; `selected_ids` / `hover_id` join on it |
| Gang + selection + flags | `f84` (u32) | `HoodBase.flags` `+0x84` | carried (raw word; see §2) |
| Seen-by-gang | `seen: [u8; 4]` | `Civilian.seen_by_gang` | carried |
| Order marker (anim-11) | `order_mark: bool` | `street::order_marker_of` (route head `+0x10` / head-goal kinds) | carried (derived bool) |
| Current weapon (hoods) | `weapon` | `Hood.weapon` `+0xC4` (classes 0x1C / 0x1D / 0x1F; accessor `sim::tick::hood_goals::hood`) | carried (decoded, `sim::combat::kind`; see §3) |
| Head goal kind | `goal_kind` | `sim::tick::people::head_goal` (the order `+0x54`'s goal list head, kind `+5`) | carried (see §5) |
| Fight health and stance | `fight_health`, `fight_stance` | the fight goal's `+0x10`, bits 10..13 and 14..15, same accessor | carried (decoded and emulator-checked; see §5) |
| Marker passenger of a car / truck | `rider: Option<Rider{ id, f84, seen }>` | `street::first_rider` over `sim::car_riders::passengers` | carried (classes 0x0C / 0x0D only) |
| Projectile height | `height` | `Type7219.f_1e` | carried (class 5 only) |
| Vehicle bit | `f54` | `formats::save::objects::vehicle::Vehicle` `+0x54` | carried (vehicles) |
| Bird wobble | `wobble` | `Junction.f_1c` | carried (class 6 only) |
| Marker effect offsets | `off` | map-marker effects `+0x18` / `+0x1C` | carried (class 4 only) |

**Vehicles** (classes 0x08..0x0E) carry the same position / facing / frame / kind fields through the
same `Entity` base. They have no actor part, so the gang / selection / life-state fields are `0` /
absent in the projection.

## 2. `f84` (the flags word) — what is inside it

`HoodBase.flags` (`+0x84`) is carried verbatim. Its decoded bit groups (from the `formats` comments,
ids/addresses only):

- bits 0..4: gang index (0xF = none / for hire),
- bit 0x40: wanted,
- bit 0x80: arrested,
- bits 12..16: selected for an in-week order,
- higher bits: leave-this-week, member-at-last-week-end, predefined-hood.

So **gang ownership is carried** (bits 0..4) and **the original's selected-for-order join is carried**
(bits 12..16). The player's own click-selection in the street view (`street_orders::Orders.sel`) is
front-end state, not world state, and is **not** part of `Drawable`; the two selections differ and must
not be conflated in a mod.

**How the port's street view tracks the selected hoods (read 2026-11-25, `crates/game/src/street_orders.rs`).**
The selection lives in two places that *its own* code keeps in step, and a mod may read both:

- `street_orders::Orders::sel` — the front-end list, in selection order (the original's gang `+0x2DC`).
  `map_click` → `Orders::toggle` adds or removes a hood; `Orders::clear` (Cancel, Esc, the Kill / Assault /
  Tail / Go to makers) empties it.
- the same hoods' `+0x84` bits 12..16 (`street_orders::MARK_BITS` = `0x1F000`): `toggle` sets `0x1000` on
  add and clears all five bits on remove; `clear` clears them for every listed id. Selection accepts the
  hood classes 0x1C / 0x1D / 0x1F only, alive and not arrested, of the player's gang.

The snapshot carries both (`WorldSnapshot::selected_ids`, the object ids, and each actor's `flags`), and
the layer exposes `mods::is_selected(flags)` / `SELECTION_BITS`. **There is no write path**: a mod gets an
immutable copy, and nothing in the overlay API can set `f84` or `Orders::sel`. The unit-info mod draws a
hood as selected from the flag word (the world-side truth the original's order makers read), never by
changing it.

**Hover.** The street view's own person hit test is `street_ui::Street::person_at` (0x5C6010: the
front-most sprite box at a client point, persons class 0xC..=0xE or 0xF..=0x24 with the life bits clear).
The glue calls it once per frame at the last mouse point and copies the object id into
`WorldSnapshot::hover_id`; `WorldSnapshot::hovered()` joins it on `ActorSnapshot::obj_id`. It is a read of
the same function a player's click goes through, so hover and click never disagree about who is under the
pointer.

## 3. Not carried (must not be displayed or promised)

| Concern | Where it lives | Status |
|---|---|---|
| Health | no persistent per-person health field exists in `formats` / `sim`. The melee "fight health" is transient: it lives in the fight goal's flags word `+0x10` bits 10..13, written and read by `Melee_receive` 0x465C20 (`sim::tick::melee::receive`) and `sim::combat::melee_result` (0x465C20's reaction pick), and disappears when the fight goal goes away. The only persistent life data is `Actor.bits_24b` = bits 27..29 of `+0x24` (`lifecycle::life_state`: 0 alive, 3 replaced, other non-zero gone; set by `Game_tick` on a kill). | not carried; not a persistent value at all — a "current health" cannot be shown without inventing it |
| Current weapon | `Hood.weapon` `+0xC4` (struct `formats::save::objects::person::Hood`, field `weapon`), present on the hood classes 0x1C / 0x1D / 0x1F (accessor `sim::tick::hood_goals::hood`), **not** on `HoodBase` or `Civilian`. Read by the hood's shot `Hood_shoot` 0x6F7490, the reach test of `Hood_tick` 0x6F22D0, the dying hood's stock return 0x6F84B0, and cleared weekly 0x6F9950. The values are the `sim::combat::kind` enumeration (0 = none, 1..12), mapped to a hit/damage table row by `sim::combat::gun_row` (routines 0x5A80A0 / 0x5A8140). `Person.f_58` is a different field (the carry-state / `actions.txt` animation row, not the owned weapon). | **Meaning verified, not a guess**: the kind → table-row mapping is exercised by the combat golden oracles (`sim::combat` `oracle_shots` / `oracle_melee_and_damage`, recorded from the original in the emulator — the shot and damage cases pass the weapon byte through and compare the result + seed), and the `+0xC4` offset is exercised by the whole-week field comparison. Added to `Drawable` and the snapshot; see §4 for its label. |
| Name (text) | not in `Drawable`. Text is resolved at display time by `crates/game/src/names.rs::person` / `parts` from `Actor.face` `+0x3C`, `Actor.face_part` `+0x3D`, the sex/group bits of the actor bit fields, and `HoodBase.nickname` `+0x70` (an index), against `Data/Names/Names.dat` from the player's install (read-only, at run time). | not carried in the projection; resolvable only through the name table + install |
| Gang ownership | — | carried (contradicts the old C++ inventory; the Rust projection carries `f84`) |
| Universal selected-unit join | the original's join is in `f84` bits 12..16 (carried); the player's UI click-selection is front-end state (not carried) | partially carried, see §2 |

## 4. The weapon's label: the install's own text, read at run time

The unit-info mod shows a weapon's name. It comes from the player's install, never from the repo, and the
name is the **comment line above the weapon's row in the hit table** (`Data\Hit Table`, the game's
`TextFile::open` rules: the plain `.txt` else the decrypted `.xtx`):

- The game's table tokenizer skips blank lines and `#` comment lines (`formats::xtx::TextReader`), so the
  shipped table's per-row comments are the install's only per-weapon text. The reader in
  `crates/game/src/mods_glue.rs` (`hit_table_labels`) takes the last comment above each row's length token,
  in row order, and the glue aligns it with `formats::tables::combat::WeaponTable::parse` (the same rows the
  sim reads; a row-count or parse mismatch means no labels at all).
- The *kind → row* step is the sim's own mapping (`sim::combat::gun_row`), so a hood's label is the row his
  shots actually use: kind 10 (two pistols) shows the single-pistol row's label because the shipped mapping
  sends it there (docs/BUGS.md GC2); kinds with no row (6, 7, 8, 12) have no label.
- Fallbacks, all the mod layer's own wording: kind 0 → "no weapon"; a kind without an install label or an
  install without the table → "weapon #n" (the plain kind number).
- Measured 2026-11-25 (the owner's install, `OPENGOC_GAME_DIR` set): the game's executable carries **no**
  per-weapon name strings (a byte scan of the whole file for the words its own hit table uses finds none);
  the `Help/Tooltips.dat` and `Help/Help.dat` tables (548 entries each, 0 per-weapon entries) name skills
  and commands, not weapons; of the install's 20 encrypted text tables, 2 carry per-weapon name lists (the
  hit table, whose 9 row comments are the list the mod reads, and the damage table's 8 rows), and the
  others' comments name attack types, animations or headings. The glue's test
  `mods_glue::tests::install_labels_resolve_for_the_mapped_kinds` reports **8 of 13** kinds named, exactly
  the 8 the sim's gun mapping names; a kind outside it gets none.

## 5. Health: the close fight's, and nothing else

**There is no persistent per-person health in the original.** A gun result of 3 / 4 kills outright and 1 / 2
does nothing (docs/BUGS.md GC3), and a person's ship state is only the life bits. The one health the original
keeps belongs to a **close fight** (melee), and it lives in the fight goal, not in the person:

| What | Where | Evidence |
|---|---|---|
| health | bits 10..13 of the fight goal's `+0x10` (0..15) | `Melee_receive` 0x465C20 writes it: `health = dmg < health ? health - dmg : 0` (mask `0x3C00`); `Melee_attack` 0x465330 reads it (`(flags >> 8) & 0x3C == 4` = health 1, for attack types 12 / 15), `0x4E1AC0` reads it (a squad whose hoods all have health ≤ 2), and `sim::tick::melee::receive` is the port |
| maximum | **15** | the fight goal is created with `+0x10 = 0x3C00` (15 in the four bits) by `Person_start_goal` 0x5D7110 (and the civilians' `0x4E0620` branch); the goals goldens show `(0x10, 0x3C00, 4)` on created fight goals |
| stance | bits 14..15 of the same word (0 standing, 1 hit, 2 down, 3) | `Melee_receive`'s result cases set them; `0x4E1AC0` and the stand-up code test them |
| dead | the life bits, `+0x24` bits 27..29 (`lifecycle::life_state`: 0 alive, 1 dying, 2 killed, 3 replaced), not the health | `Person_die` 0x5DB940 sets 1, state 2 is set later (TODO where); the street drawing drops state 3 |

**Measured with the original's code** (`python tools/mods_healthcase.py`, `tools/pe_emu.py` on fabricated
memory: a fabricated CART with one result of damage 3 in every list, two fabricated people whose fight goals
carry the health, the person message handler 0x5D6B70 with code 0x11 → `Melee_receive`):

| seed | health in | health out | damage drawn |
|---|---|---|---|
| `0x1234` | 15 | 13 | 2 |
| `0x1234` | 2 | 0 | 2 (clamped) |
| `0x4321` | 15 | 12 | 3 |
| `0x4321` | 2 | 0 | 3 (clamped) |
| `0x777` | 15 | 14 | 1 |
| `0x777` | 2 | 1 | 1 |

The flags word kept its hit bit (bit 9, set by the fight start) and took the front bit, and the health never
rose. The port computes the same: `sim::combat::melee_result` with the same fabricated table, attack, hit /
front and seed gives 13 / 0 / 12 / 0 / 14 / 1 (`game::mods_glue::tests::fight_health_matches_the_emulators_melee_reaction`).
The author's committed melee golden (the melee case folder's golden file, recorded from the original)
shows the same field: in `recv_0_t0` the receiver's goal `+0x10` goes from `0x3E08` (health 15, hit bit set)
to `0x3A09` (health 14, the front bit and the result's facing/stance bits set).

**What the mod shows**: `health n / 15` when a kind-13 goal is at the person's head, with `hit` / `down` from
the stance bits, and `not in a fight` otherwise — never a made-up number outside a fight. The head goal's kind
is shown as `order #k` (a number; the original has no text names for goal kinds), and the gang index and
weapon as before. The chain is covered end to end on a real street view by
`game::mods_glue::tests::a_hood_outdoors_carries_his_fight_health_in_the_snapshot`: a hood of the player's gang
is moved to a street tile, given an order with a fight goal of health 9 / stance 1, the view is centred on him
and drawn, the street view's own person hit test finds him under a client point, the snapshot carries him with
that health and kind, and the unit-info mod's panel text names `health 9 / 15` and `order #13`.

Not carried, so not shown: a person's car link (`+0xA4`) — a hood riding in a car is not drawn as a person, so
the panel can never see him; "indoors" (no such field was found; the class-7 carry state is an animation, not
health); a name (not in the projection; see §3).

## 6. What this means for the snapshot and the mods

- The snapshot carries position, facing, frame, action, animation, kind/class, life state (raw bits),
  game id, `f84`, `seen`, the order marker, the marker-passenger id and the hood's weapon — exactly
  `Drawable`, copied.
- The unit-info mod shows the **weapon** (a carried, decoded field) of the hovered and the selected hoods,
  labelled from the install's table text (§3b). It cannot show **health** (no persistent health exists) and
  must not; that gap is recorded above.
- The minimap needs tile data the actor projection does not carry (building / street layout). That is
  the next page's job (docs/mods-design.md §6): the snapshot is extended with copied, display-safe tile
  fields from `sim::map::Map` (the same in-memory grid the street drawing already uses), not from game
  assets.
