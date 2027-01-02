#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Write independently invented rules data for an asset pack (stage 5, docs/design/asset-stage5.md).

Writes the families the engine can take from a pack: the tables as `<out>/tables/<ID>.txt` (`HIT_TABLE` in step 1,
`DAMAGE_TABLE`, `BUSINESS_SUSPICION` and `INCOME_GROUPS` in step 2, `CART`, `CHARACTER_GENERATION` and `HOODS` in
step 3, `ILLEGAL_ECONOMICS`, `ILLEGAL_PROFIT` and `CRIME` in step 4, `MARKET_SHARE` and `LAND_VALUE_REDUCTIONS` in
step 5, `CONSTANTS` in steps 6 and 7, `ECONOMICS`, `RUNNING_COSTS` and `EMPTY_LAND_COST` in step 8, `ACTIONS` in step 10; `HEADS`, `LOCATIONS` and `DAMAGE_DAT` in step 10 as `world/*.json`), the name pools as `<out>/world/names.json`
(`NAMES`, step 3) and the street name lists as `<out>/world/streets.json` (`STREETS`, step 4). It reads no install and no
game file. Every number and word comes from the simple rules below, not from any original value; the data is NOT the
original's and a game started with it is not exact (docs/status/stage5-step1.md to stage5-step8.md).

HIT_TABLE: hit chance in percent, per weapon row and range in tiles.

* ranged rows (0, 1, 2, 3, 8): 10 ranges; chance(r) = base * (10 - r) // 10, so it falls in equal steps from
  `base` at range 0 to `base // 10` at range 9;
* melee rows (4, 5, 6, 7): 3 ranges; chance = [base, base // 2, 0] (reach of one tile);
* base per row: 75, 65, 85, 55, 70, 60, 65, 40, 75 (row order 0..8).

DAMAGE_TABLE: 8 rows (0 to 7), each with 8 entries per range of its hit row (ranged 10 ranges = 80 entries, melee 3
ranges = 24). Result codes 0 to 4 (4 is the most severe). For range r and slot k (0 to 7):

* c4 = max(0, 4 - r // 2) for ranged rows, max(0, 2 - r) for melee rows;
* result = 4 if k < c4; else 3 if k < c4 + 2; else 2 if k < c4 + 4; else 1;
* then capped per row: 4, 4, 4, 4, 2, 3, 4, 2.

BUSINESS_SUSPICION: 150 rows by 15 columns; cell(row, col) = (row + 2 * col) % 3 (values 0, 1, 2).

INCOME_GROUPS: 16 land value bands, with separate columns for shops and homes.

CART: 16 attack types (ids 0 to 15 in file order), four non-empty result lists each, in file order: miss from
behind, hit from behind, miss from the front, hit from the front. A result is `id, trigger frame, wait, miss turns,
damage`; the engine's reaction code knows ids 0 to 12. For attack type t:

* miss from behind: id 7, plus id 10 when t % 3 == 0; miss from the front: id 7, plus id 10 when t % 2 == 0; all
  with frame 0, miss turns 0, damage 0;
* hit from behind: ids 0 and 1, plus 5 when t >= 8; hit from the front: ids 0, 2 and 3, plus 5 when t >= 8, plus 8
  when t % 4 == 3; all with frame 1 + t % 4, miss turns t % 2, damage 1 + t % 4 (1 to 4);
* wait is always 0.

CHARACTER_GENERATION: 20 types. For type i and skill row j (0 to 9): weight 5 + 5 * (i % 5); intelligence min
32 + 8 * (i % 8), range 64; skill min 4 * ((i + j) % 8), range 16 + 2 * ((i * j) % 9). Halve both skill numbers
for intimidation (row 6) to limit protection takeovers. The largest skill is 59 (the
skill scale ends at 63) and the largest intelligence 151.

HOODS: 24 predefined hoods. For hood i: gender i % 2; intelligence 96 + 6 * (i % 10); skill row j (file order)
20 + (3 * i + 5 * j) % 30; ethnic group i % 15; first name (7 * i + 3) % 200; surname (11 * i + 5) % 200; nickname
(13 * i + 1) % 200; head from the matching portrait pool, features within that face bank (also for the rankings).

NAMES (`world/names.json`, rule names-v1; no external word list, every word below is written for this project and
carries no licence beyond the project's): 15 groups of male, female and surname lists, and a nickname list; every list
has 256 distinct entries (an index is a byte, and 256 covers any saved name pool). For group g, list kind k (0 male,
1 female, 2 surname) and entry i (0 to 255): the first syllable is ONSET[i % 16] + NUCLEUS[(i // 16 + g + k) % 16],
the ending is ENDINGS[k][(i + 3 * g) % 6] (male, female) or [(i + 3 * g) % 8] (surname), capitalised. The first
syllable is different for every i of a list, then reviewed substitutions replace whole names in place.
Nickname i is ADJECTIVES[i % 16] + " " + NOUNS[i // 16]. The `provenance` field of the file says so.

ILLEGAL_ECONOMICS: 15 records (the engine reads exactly 15), for record i (0 to 14): the name is the i-th entry of
a list of 15 invented names in this file (NAMES15); profit group i % 15; capacity group i % 6; running cost group
i % 8; land value min 20 + 8 * (i % 8), max min + 120; set-up time 2 + i % 5; contents i % 5; populace i % 4;
inherent costs 10 + 3 * (i % 7); stock value 5 + 2 * (i % 6); size 1 + i % 3; inherent profit i % 4; building
reference i % 8; set-up cost 1000 + 500 * i; union i % 4; capacity 4 + i % 5; goods flags (liquor, stolen,
counterfeit, supplier, consumer) follow the ledger roles below; the five phrases are the name
after the plain English words "a" (or "an"), "the", "at the", "of the", "on the" (the game prints a phrase alone, so
it carries the name: the job card's place row, the newspaper). Cross-check: every profit group has a column of
INCOME_GROUPS (64), every building reference a column of the running costs table (the generator assumes at least 8
columns), every capacity group a column of ILLEGAL_PROFIT. TODO(verify): the roles of the record indices (the
engine's production code treats types 2 and 8 specially); the invented rows do not give those two a role.

ILLEGAL_PROFIT: 8 rows (businesses present, file row r means r + 1) by 6 columns (capacity group c); cell
80 + 20 * c + 20 * (7 - r), so the profit ratio (times 100) falls as more businesses are present and rises with
the group.

CRIME (rule crime-v4; v1 was a role-blind formula, v2 gave too many orders the whole week and v3's sentences and investigations lost gangs, docs/status/stage5-step7.md): 61
records (the engine reads exactly 61); the record index is the order type, so the rule is by role. Roles: plain
orders, minor crimes (7, 17, 18, 19, 31, 34, 37, 41), violent crimes (20, 21, 23 to 28) and racket upkeep (44 to
60); tables CRIME_TIME, CRIME_MEN, CRIME_RECORD, CRIME_RISK and CRIME_PRIORITY in this file hold every number.
Order time is in ticks (12000 the week, used only by the goto and the lawyer's two week-long jobs; orders that walk
an area add it per block, building or tile, so those are small; the rest 300 to 3000, rackets 900); suspicion is 0 for plain orders and 60 to 120 for crimes (the engine gives a hood suspicion only from 60 up);
sentence 0 for plain orders, 1 to 4 for crimes; investigation in weeks, 1 to 4; the log names follow the order guide and the newspaper
string "0" (none). TODO(verify): the scale of the risk bytes (no reader here).

ECONOMICS, RUNNING_COSTS, EMPTY_LAND_COST (step 8, one block: the three are routed together): a business list of the
engine's shape (groups of 117, 33, 1, 1, 1, 3, 14 and 1 records; the landmark and three-tile records the code names by
number), independent trades from blender.buildings.roles, and numbers from
the economy knobs (ECONOMY_KNOBS): set-up cost (`econ_price` times a tier price), city capacity (`econ_capacity` buildings of an
average trade times a tier weight, times 64), inherent profit (`econ_profit` times a tier weight), protection money
(`econ_protection`), plus lv windows, profit groups 0 to 14, building references 0 to 7, float = half the set-up cost. The
structural columns used in play are also written into the scenario. RUNNING_COSTS is 8
columns by 16 land bands, `cost_fraction` percent of the middling income (the inherent profit of the commercial records of
that building reference) times (1 + band / 15). EMPTY_LAND_COST is one column, `land_multiple` times the cheapest commercial
set-up cost times a rising fraction of the band.

MARKET_SHARE: 40 entries `number factor`, number owned 1 to 40, every factor 100 (a percentage of the full cost):
owning more businesses of a type makes no difference. This is the neutral rule, not a balance proposal (a
declining schedule needs a decision, docs/status/stage5-step5.md).

LAND_VALUE_REDUCTIONS: five numbers (fires, bombs, kills, kidnaps, robberies), all 16: one land value band (the
tables index land value in steps of 16) per event kind. Nothing in the engine reads the values yet. TODO(verify):
their unit.

ACTIONS (rule actions-v1, step 10): 13 rows (body sets) by 51 columns (actions); cell(row, col) = col: action `c`
plays animation `c` for every body set. The generated actor description (`procedural-v2`) numbers its people
animations the same way. Columns 0 to 2 (walk, run, stand) must exist; the pack route checks the numbers fit a byte.

SCENARIO, SCENARIO_MULTIPLAYER, TUTORIAL (rule menus-v1, step 11): our single-player starts and empty multiplayer
and tutorial lists. SCENARIO_STATE writes one unpacked template per start, with a seed, game options, empty city
blocks, class prototypes and name bitmaps for the procedural city builder.

HEADS (`world/heads.json`, rule heads-v1, step 10): portrait tables for the generated portrait art
(tools/blender/portraits/layout.py: 62 faces, 21 outfit sets), one file for every size and for the hatless set.
Faces 0 to 32 are men, 33 to 59 women (60 and 61 are in the art but in no list). Every face is the same bank
layout (photo ground 17, head 0, hair 1-4, eyes 5-10, nose 11-12, mouth 13-16). Face i: outfit group 0 (men) or 1
(women), walking-sprite style i % 8. Name group g (0 to 13): the men m with m % 14 == g and the women w with
(w - 33) % 14 == g; group 14 repeats group 0 (so the menu's count of men, 33, is the count over the first 14 groups).
Outfit slots 0 to 3 and 9 take the formal sets, 4 the uniform, 5 to 7 the casual sets, 8 the clergy and 10 the hats with
a press card (women have neither, so they dress formally there). An outfit set's first layer lists the set's runs in the
upper half of its bank and the second layer the same runs one half lower (all the clothes are drawn there).

LOCATIONS (`world/locations.json`, rule locations-v1, step 10): 551 locations (saved maps name locations by number),
308 records in 14 categories starting at 0, 95, 95, 95, 245, 245, 245, 246, 249, 263, 267, 270, 306, 307 (the counts the
scenario files and the callers index). Every location is a 6-row grid of 5 columns (4 on even rows) of one piece of
the generated piece bank (piece n is a road, paving, grass, water, masonry or roof by n % 6: ground locations use
road, paving and grass, middle and extra floors masonry, tops roofs), the same in all four views. Record r: ground
location r, doors on all four sides in the middle except category 11 (none), no storeys except categories 3, 7, 8, 9
and 11, which take sequence r % 3 (category 3 every fourth record also the next). 3 sequences of 2 middle floors, 1
extra piece when the sequence number is odd, 3 tops; 4 colours in each of the two colour lists, 2 overlay
locations, 4 special locations and one rubble record of 16 locations for each of the 3 rubble lists. For a rendered
street bank, locations-v2 replaces just the grids, assembling staggered cells from the project's module layouts.
With the rendered rooftop bank, the flag selects a matching overhead tile instead of cycling through kerbs.
Generate data after art so that the matching banks can be detected.

DAMAGE_DAT (`world/damage.json`, rule damage-v1, step 10): the marker scripts of burning and destroyed buildings and
the frame count of each overlay bank (the generated Damage.dat bank has 16 frames). Script 0 (a burning building,
16 steps): one effect of bank 0 per step at x 16 + 6 * (step % 4), y 64 + 4 * (step % 3). Script 1 (a destroyed
building, both sides, 12 steps): two effects of bank 0 per step, the first at x 8 + 4 * (step % 3), y 72, the
second at x 40 - 4 * (step % 3), y 60 + 4 * (step % 2); step 0 refreshes the damaged-building looks.

STREETS (`world/streets.json`, rule streets-v1; every word below is written for this project): `vertical` is 48
tree names followed by 40 landform names, each + " Ave" for a tree and + " Rd" for a landform (88 names);
`horizontal` is the ordinals "1st St" to "64th St" followed by 16 bird names + " St" (80 names). The engine needs
at least 81 and 65 (the largest supported city), at most 17 characters each, all distinct.

CONSTANTS (step 6 sheet, routed in step 7; part of the default pack): ten knobs (CONSTANTS_KNOBS, each with a
mid-difficulty default) expand into the 138 numbers by `constants_table`; every rule is in
docs/status/stage5-step6.md. No number is an original value.

The files use the engine's table syntax (counts, lengths, cells, `#` comment lines). The limits the engine enforces on
a pack table (see crates/formats/src/tables) and the hit/damage cross-check are checked here too, so a bad rule edit
fails at generation, not at game start.

    python tools/make_data_pack.py <output-directory> [--families HIT_TABLE,DAMAGE_TABLE,...]
    python tools/make_data_pack.py <output-directory> --families CONSTANTS [--knobs fear_level=100,bribe=150]

After changing the city builder or the default pack, build the release game tests
with cargo test --release -p game --bin game --no-run, then pass the printed
test executable to --screen-starts. This refreshes independent_seeds.json
for Python-only builds. Run the pack tests and independent_opening_ledgers
afterwards to check the whole set and two weeks of payroll.
"""
import argparse
import json
import pathlib
from typing import NamedTuple

from blender.buildings.roles import ROLES

ROWS = 9
MAX_RANGES = 32
MAX_CHANCE = 100
RANGED_ROWS = (0, 1, 2, 3, 8)
BASES = (75, 65, 85, 55, 70, 60, 65, 40, 75)
RANGED_LEN = 10
MELEE_LEN = 3

DAMAGE_ROWS = 8
DAMAGE_MAX_RESULT = 4
DAMAGE_CAPS = (4, 4, 4, 4, 2, 3, 4, 2)

SUSPICION_ROWS = 150
SUSPICION_COLS = 15
SUSPICION_MAX = 2

INCOME_ROWS = 16
BASE_GROUPS = 15
HOUSE_GROUP = BASE_GROUPS
FIRST_TRADE_GROUP = HOUSE_GROUP + 1
TRADE_BASE = (12, 10, 8, 6, 4, 2)  # base income column for each price tier
INCOME_COLUMNS = FIRST_TRADE_GROUP + len(TRADE_BASE)
INCOME_MAX_COLUMNS = 64
INCOME_MAX_GROUP = 32767  # the cells are 16 bits


def hit_row(row):
    base = BASES[row]
    if row in RANGED_ROWS:
        return [base * (RANGED_LEN - r) // RANGED_LEN for r in range(RANGED_LEN)]
    return [base, base // 2, 0]


def hit_table():
    return [hit_row(row) for row in range(ROWS)]


def validate_hit_table(rows):
    """Raise ValueError on anything the engine's pack loader would refuse."""
    if len(rows) != ROWS:
        raise ValueError(f"hit table has {len(rows)} rows, expected {ROWS}")
    for i, row in enumerate(rows):
        if not 1 <= len(row) <= MAX_RANGES:
            raise ValueError(f"hit table row {i} has length {len(row)}, expected 1 to {MAX_RANGES}")
        for j, v in enumerate(row):
            if not 0 <= v <= MAX_CHANCE:
                raise ValueError(f"hit table row {i} cell {j} is {v}, expected 0 to {MAX_CHANCE}")
        if not any(row):
            raise ValueError(f"hit table row {i} never hits (every cell is 0)")


def hit_table_text(rows=None):
    rows = hit_table() if rows is None else rows
    validate_hit_table(rows)
    lines = [
        "# Invented hit chances (percent) by weapon row and range in tiles.",
        "# Generated by tools/make_data_pack.py from a simple rule; not original data.",
        "# Row count, then per row: length, cells.",
        str(len(rows)),
    ]
    for i, row in enumerate(rows):
        kind = "ranged" if i in RANGED_ROWS else "melee"
        lines += [f"# row {i} ({kind})", str(len(row)), " ".join(map(str, row))]
    return "\n".join(lines) + "\n"


def damage_row(row):
    ranged = row in RANGED_ROWS
    out = []
    for r in range(RANGED_LEN if ranged else MELEE_LEN):
        c4 = max(0, 4 - r // 2) if ranged else max(0, 2 - r)
        for k in range(8):
            v = 4 if k < c4 else 3 if k < c4 + 2 else 2 if k < c4 + 4 else 1
            out.append(min(v, DAMAGE_CAPS[row]))
    return out


def damage_table():
    return [damage_row(row) for row in range(DAMAGE_ROWS)]


def validate_damage_table(rows):
    if len(rows) != DAMAGE_ROWS:
        raise ValueError(f"damage table has {len(rows)} rows, expected {DAMAGE_ROWS}")
    for i, row in enumerate(rows):
        if len(row) == 0 or len(row) % 8 or len(row) > 8 * MAX_RANGES:
            raise ValueError(f"damage table row {i} has length {len(row)}, expected a multiple of 8 from 8 to {8 * MAX_RANGES}")
        for j, v in enumerate(row):
            if not 0 <= v <= DAMAGE_MAX_RESULT:
                raise ValueError(f"damage table row {i} cell {j} is {v}, expected 0 to {DAMAGE_MAX_RESULT}")
        if not any(row):
            raise ValueError(f"damage table row {i} never does damage (every cell is 0)")


def cross_check_hit_damage(hit, damage):
    for i, (h, d) in enumerate(zip(hit, damage)):
        last = max((j for j, c in enumerate(h) if c > 0), default=None)
        if last is not None and len(d) < 8 * (last + 1):
            raise ValueError(f"hit table row {i} can hit at range {last} but damage table row {i} has {len(d)} entries, needs {8 * (last + 1)}")


def _table_text(header, rows):
    lines = [f"# {h}" for h in header] + [str(len(rows))]
    for i, row in enumerate(rows):
        lines += [f"# row {i}", str(len(row)), " ".join(map(str, row))]
    return "\n".join(lines) + "\n"


def damage_table_text(rows=None, hit=None):
    rows = damage_table() if rows is None else rows
    validate_damage_table(rows)
    cross_check_hit_damage(hit_table() if hit is None else hit, rows)
    return _table_text(["Invented damage results (0 none to 4 most severe), 8 entries per range, by weapon row.",
                        "Generated by tools/make_data_pack.py from a simple rule; not original data.",
                        "Row count, then per row: length, cells."], rows)


def suspicion_table():
    return [[(row + 2 * col) % 3 for col in range(SUSPICION_COLS)] for row in range(SUSPICION_ROWS)]


def validate_suspicion(rows):
    if len(rows) != SUSPICION_ROWS or any(len(r) != SUSPICION_COLS for r in rows):
        raise ValueError(f"business suspicion must be {SUSPICION_ROWS} rows of {SUSPICION_COLS} cells")
    for i, row in enumerate(rows):
        for j, v in enumerate(row):
            if not 0 <= v <= SUSPICION_MAX:
                raise ValueError(f"business suspicion row {i} column {j} is {v}, expected 0 to {SUSPICION_MAX}")


def suspicion_text(rows=None):
    rows = suspicion_table() if rows is None else rows
    validate_suspicion(rows)
    head = ["# Invented business-to-illegal-business suspicion classes (0, 1, 2), one row per legal business type.",
            "# Generated by tools/make_data_pack.py from a simple rule; not original data."]
    return "\n".join(head + [" ".join(map(str, r)) for r in rows]) + "\n"


def income_table(knobs=None):
    """16 land value bands by profit group.

    A profit group is 3 * level + r (level 0 to 4, r 0 to 2); the dearer trades have the higher levels. A cell is
    (18 + r) * max(level, 1) * (1 + band / 5) times the income knob `econ_income` percent, so it rises with the land
    value and with the level. No cell is 15 to 17 at the default knob: that is the class the new-city HQ search takes
    a business for, and the engine's own table has none, so an HQ is always a house (as in the engine)."""
    k = economy_knobs(knobs)
    rows = []
    for band in range(INCOME_ROWS):
        row = []
        for g in range(BASE_GROUPS):
            level, r = divmod(g, 3)
            row.append(round(k["econ_income"] / 100 * (18 + r) * max(level, 1) * (1 + band / 5)))
        # Every crew starts from a house. Give its front enough steady
        # trade for the starting payroll even in a poor neighbourhood.
        row.append(round(k["econ_income"] / 100 * (520 + 8 * band)))
        # With demand matched to supply, twice the base earnings keeps
        # ordinary quotes near their old median without changing rackets.
        row.extend(2 * row[g] for g in TRADE_BASE)
        rows.append(row)
    return rows


def validate_income(rows):
    if len(rows) != INCOME_ROWS:
        raise ValueError(f"income groups has {len(rows)} rows, expected {INCOME_ROWS}")
    cols = len(rows[0])
    if not 1 <= cols <= INCOME_MAX_COLUMNS:
        raise ValueError(f"income groups has {cols} columns, expected 1 to {INCOME_MAX_COLUMNS}")
    for i, row in enumerate(rows):
        if len(row) != cols:
            raise ValueError(f"income groups row {i} has {len(row)} cells, expected {cols}")
        for j, v in enumerate(row):
            if not 0 <= v <= INCOME_MAX_GROUP:
                raise ValueError(f"income groups row {i} column {j} is {v}, expected 0 to {INCOME_MAX_GROUP}")


def income_text(rows=None, knobs=None):
    rows = income_table(knobs) if rows is None else rows
    validate_income(rows)
    head = ["# Invented income groups: column count, then 16 rows (land value // 16) of one cell per profit group: the weekly",
            "# income class (15 to 17 is the class a new-city HQ takes over). Generated by tools/make_data_pack.py from",
            "# the income knob; not original data.", str(len(rows[0]))]
    return "\n".join(head + [" ".join(map(str, r)) for r in rows]) + "\n"


CART_ATTACKS = 16
CART_MAX_RESULTS = 16
CART_MAX_ID = 12
CART_MAX_FRAME = 15
CART_MAX_DAMAGE = 15
CART_LISTS = ("miss from behind", "hit from behind", "miss from the front", "hit from the front")


def cart_table():
    """Per attack type, four lists (file order) of (id, frame, wait, miss turns, damage)."""
    out = []
    for t in range(CART_ATTACKS):
        hit = (1 + t % 4, t % 2, 1 + t % 4)  # frame, miss turns, damage
        miss_ids = lambda extra: [7] + ([10] if extra else [])
        behind = [0, 1] + ([5] if t >= 8 else [])
        front = [0, 2, 3] + ([5] if t >= 8 else []) + ([8] if t % 4 == 3 else [])
        out.append([
            [(i, 0, 0, 0, 0) for i in miss_ids(t % 3 == 0)],
            [(i, hit[0], 0, hit[1], hit[2]) for i in behind],
            [(i, 0, 0, 0, 0) for i in miss_ids(t % 2 == 0)],
            [(i, hit[0], 0, hit[1], hit[2]) for i in front],
        ])
    return out


def validate_cart(attacks):
    if len(attacks) != CART_ATTACKS:
        raise ValueError(f"cart table has {len(attacks)} attack types, expected {CART_ATTACKS}")
    for t, lists in enumerate(attacks):
        if len(lists) != 4:
            raise ValueError(f"cart attack type {t} has {len(lists)} lists, expected 4")
        for l, results in enumerate(lists):
            if not 1 <= len(results) <= CART_MAX_RESULTS:
                raise ValueError(f"cart attack type {t} list {CART_LISTS[l]} has {len(results)} results, expected 1 to {CART_MAX_RESULTS}")
            for k, (rid, frame, wait, miss, damage) in enumerate(results):
                for name, v, hi in (("id", rid, CART_MAX_ID), ("frame index", frame, CART_MAX_FRAME), ("wait time", wait, 0),
                                    ("miss turns", miss, 1), ("damage", damage, CART_MAX_DAMAGE if l % 2 else 0)):
                    if not 0 <= v <= hi:
                        raise ValueError(f"cart attack type {t} list {CART_LISTS[l]} result {k}: {name} is {v}, expected 0 to {hi}")


def cart_text(attacks=None):
    attacks = cart_table() if attacks is None else attacks
    validate_cart(attacks)
    lines = ["# Invented melee reaction results by attack type (CART syntax).",
             "# Generated by tools/make_data_pack.py from a simple rule; not original data.",
             "# Attack count, then per attack: id and four lists (miss behind, hit behind, miss front, hit front),",
             "# each a count and results `id frame wait miss-turns damage`.", str(len(attacks))]
    for t, lists in enumerate(attacks):
        lines.append(f"# attack type {t}")
        lines.append(str(t))
        for l, results in enumerate(lists):
            lines.append(f"{len(results)}  # {CART_LISTS[l]}")
            lines += [" ".join(map(str, r)) for r in results]
    return "\n".join(lines) + "\n"


CG_TYPES = 20
CG_MIN_TYPES = 17
CG_MAX_TYPES = 64
CG_MAX_WEIGHT = 1000
CG_MAX_SKILL = 63
SKILL_ROWS = 10


def character_generation_table():
    """Per type: weight, (intelligence min, range), then ten (skill min, range)."""
    out = []
    for i in range(CG_TYPES):
        skills = [(4 * ((i + j) % 8), 16 + 2 * ((i * j) % 9)) for j in range(SKILL_ROWS)]
        # Extortion (0x4DD9C0) compares slot 6 with the owner's attitude.
        minimum, span = skills[6]
        skills[6] = (minimum // 2, span // 2)
        out.append((5 + 5 * (i % 5), (32 + 8 * (i % 8), 64), skills))
    return out


def validate_character_generation(types):
    if not CG_MIN_TYPES <= len(types) <= CG_MAX_TYPES:
        raise ValueError(f"character generation has {len(types)} types, expected {CG_MIN_TYPES} to {CG_MAX_TYPES}")
    for i, (weight, intel, skills) in enumerate(types):
        if not 1 <= weight <= CG_MAX_WEIGHT:
            raise ValueError(f"character generation type {i}: weight is {weight}, expected 1 to {CG_MAX_WEIGHT}")
        if len(skills) != SKILL_ROWS:
            raise ValueError(f"character generation type {i} has {len(skills)} skill rows, expected {SKILL_ROWS}")
        for name, (lo, rng), top in [("intellect", intel, 255)] + [(f"skill row {j}", sk, CG_MAX_SKILL) for j, sk in enumerate(skills)]:
            if not 0 <= lo <= top or rng < 1 or lo + rng - 1 > top:
                raise ValueError(f"character generation type {i}: {name} is min {lo} range {rng}, largest value must be at most {top}")


def character_generation_text(types=None):
    types = character_generation_table() if types is None else types
    validate_character_generation(types)
    lines = ["# Invented random hood types: weight, intelligence min and range, then ten skill rows of min and range.",
             "# Generated by tools/make_data_pack.py from a simple rule; not original data.", str(len(types))]
    for i, (weight, intel, skills) in enumerate(types):
        lines.append(f"# type {i}")
        lines.append(f"{weight} {intel[0]} {intel[1]}")
        lines += [f"{lo} {rng}" for lo, rng in skills]
    return "\n".join(lines) + "\n"


HOODS_COUNT = 24
HOODS_MAX = 40
HOOD_FIELDS = ("sex id", "intellect") + tuple(f"skill row {j}" for j in range(SKILL_ROWS)) + (
    "group id", "given-name id", "family id", "alias id", "head id", "hair id", "eye id", "nose id", "mouth id")
HOOD_MAX = (1, 255) + (63,) * SKILL_ROWS + (14, 255, 255, 255, 63, 3, 7, 1, 7)


def _preset_portrait(heads, i):
    # The bit fields have room for more variants than our face banks.
    pool = heads["parts"][i % NAME_GROUPS][i % 2]
    face = pool[i % len(pool)]
    counts = heads["faces"][face]["kinds"]
    return [face, i % counts[4], i % counts[3], i % counts[2], (i // 2) % counts[5]]


def hoods_table():
    heads = heads_table()
    return [[i % 2, 96 + 6 * (i % 10)] + [20 + (3 * i + 5 * j) % 30 for j in range(SKILL_ROWS)]
            + [i % NAME_GROUPS, (7 * i + 3) % 200, (11 * i + 5) % 200, (13 * i + 1) % 200] + _preset_portrait(heads, i)
            for i in range(HOODS_COUNT)]


def validate_hoods(rows):
    if not 1 <= len(rows) <= HOODS_MAX:
        raise ValueError(f"hoods table has {len(rows)} records, expected 1 to {HOODS_MAX}")
    for i, row in enumerate(rows):
        if len(row) != len(HOOD_FIELDS):
            raise ValueError(f"hood {i} has {len(row)} fields, expected {len(HOOD_FIELDS)}")
        for name, v, hi in zip(HOOD_FIELDS, row, HOOD_MAX):
            if not 0 <= v <= hi:
                raise ValueError(f"hood {i}: {name} is {v}, expected 0 to {hi}")


def hoods_text(rows=None, names=None):
    rows = hoods_table() if rows is None else rows
    validate_hoods(rows)
    cross_check_hoods_names(rows, names_table() if names is None else names)
    lines = ["# Invented predefined hoods: gender, intelligence, ten skills (file order), ethnic group, first name,",
             "# surname and nickname index, head, hair, eyes, nose, mouth. Generated by tools/make_data_pack.py from a",
             "# simple rule; not original data.", str(len(rows))]
    for i, row in enumerate(rows):
        lines.append(f"# hood {i}")
        lines.append(" ".join(map(str, row)))
    return "\n".join(lines) + "\n"


NAME_GROUPS = 15
NAME_LIST = 256
NAME_MAX_LEN = 31
ONSETS = ["b", "d", "f", "g", "h", "j", "k", "l", "m", "n", "p", "r", "s", "t", "v", "w"]
NUCLEI = ["a", "e", "i", "o", "u", "ar", "el", "in", "or", "un", "an", "en", "il", "ol", "ur", "em"]
ENDINGS = [["o", "an", "us", "er", "is", "on"], ["a", "ia", "elle", "ina", "ora", "ie"],
           ["son", "ton", "ley", "ford", "man", "wick", "well", "dale"]]
ADJECTIVES = ["Lucky", "Big", "Quick", "Silent", "Red", "Old", "Lazy", "Sharp", "Wild", "Iron", "Cold", "Sweet",
              "Dusty", "Brave", "Slim", "Grim"]
NOUNS = ["Fox", "Hawk", "Bear", "Wolf", "Crow", "Mule", "Pike", "Moth", "Toad", "Lynx", "Boar", "Stag", "Wren", "Ox",
         "Hare", "Crab"]
NAMES_PROVENANCE = ("Generated by tools/make_data_pack.py, rule names-v1: syllables, substitutions and nicknames written for this "
                    "project, no external word list and no original data.")


# Review complete combinations, including those that sound like jokes when spoken.
# Replace by spelling within each kind so every occurrence keeps its saved group and index.
NAME_SUBSTITUTIONS = (
    {
        "Banus": "Basil", "Beer": "Bernard", "Benis": "Bennett", "Biner": "Bert",
        "Bolus": "Boyd", "Boo": "Bruno", "Boron": "Byron", "Danus": "Daniel",
        "Demo": "Dominic", "Demon": "Desmond", "Doo": "Douglas", "Fanus": "Francis",
        "Felon": "Felix", "Fenis": "Fred", "Foo": "Frank", "Furer": "Florian",
        "Ganon": "Gabriel", "Genus": "George", "Goo": "Gordon", "Goon": "Gilbert",
        "Hanus": "Harold", "Heman": "Herman", "Hoo": "Hugh", "Hoon": "Horace",
        "Joo": "Joseph", "Koon": "Karl", "Kolon": "Kenneth", "Loo": "Louis",
        "Loon": "Lionel", "Melon": "Melvin", "Memer": "Milton", "Menus": "Maurice",
        "Minus": "Martin", "Moan": "Morris", "Moo": "Morgan", "Moron": "Matthew",
        "Nanus": "Nathan", "Nano": "Neil", "Neo": "Norman",
        "Panus": "Paul", "Pener": "Percy", "Penis": "Peter", "Penus": "Philip",
        "Piis": "Pierce", "Poo": "Patrick", "Poon": "Preston", "Puus": "Perry",
        "Ranus": "Raymond", "Sanus": "Samuel", "Seman": "Simon", "Sinus": "Silas",
        "Tanus": "Thomas", "Toon": "Edwin", "Vanus": "Vincent", "Wanus": "Walter",
    },
    {
        "Fanie": "Flora", "Furie": "Frances", "Hoora": "Helen", "Horelle": "Hazel",
        "Horie": "Hattie", "Horora": "Harriet", "Pea": "Pearl", "Peelle": "Phoebe",
        "Peie": "Prudence", "Penie": "Pauline", "Piie": "Patricia", "Poora": "Polly",
        "Tuna": "Theresa", "Wiia": "Winnie", "Wiie": "Wilma",
    },
    {
        "Bowell": "Baxter", "Dildale": "Dalton", "Farton": "Finch", "Futon": "Foster",
        "Heman": "Hayes", "Horson": "Hudson", "Nudale": "Newton", "Pison": "Parker", "Seman": "Sutton",
        "Turdale": "Turner", "Wanton": "Walsh", "Willey": "Whitney",
    },
)


def name_entry(g, k, i):
    first = ONSETS[i % 16] + NUCLEI[(i // 16 + g + k) % 16]
    ends = ENDINGS[k]
    name = (first + ends[(i + 3 * g) % len(ends)]).capitalize()
    return NAME_SUBSTITUTIONS[k].get(name, name)


def names_table():
    groups = [{"male": [name_entry(g, 0, i) for i in range(NAME_LIST)],
               "female": [name_entry(g, 1, i) for i in range(NAME_LIST)],
               "surnames": [name_entry(g, 2, i) for i in range(NAME_LIST)]} for g in range(NAME_GROUPS)]
    return {"provenance": NAMES_PROVENANCE, "groups": groups,
            "nicknames": [f"{ADJECTIVES[i % 16]} {NOUNS[i // 16]}" for i in range(NAME_LIST)]}


def _check_name_list(what, lst):
    if not 1 <= len(lst) <= NAME_LIST:
        raise ValueError(f"names: {what} has {len(lst)} entries, expected 1 to {NAME_LIST}")
    seen = set()
    for i, n in enumerate(lst):
        if not (1 <= len(n) <= NAME_MAX_LEN and n[0].isascii() and n[0].isalpha() and not n.endswith(" ")
                and all((c.isascii() and c.isalpha()) or c in " '-" for c in n)):
            raise ValueError(f"names: {what} entry {i} is not a name")
        if n.lower() in seen:
            raise ValueError(f"names: {what} entry {i} repeats an earlier entry")
        seen.add(n.lower())


def validate_names(names):
    if not names.get("provenance", "").strip():
        raise ValueError("names: the provenance field must say where the words come from")
    if len(names["groups"]) != NAME_GROUPS:
        raise ValueError(f"names: {len(names['groups'])} groups, expected {NAME_GROUPS}")
    for g, grp in enumerate(names["groups"]):
        for key, label in (("male", "male first names"), ("female", "female first names"), ("surnames", "surnames")):
            _check_name_list(f"group {g} {label}", grp[key])
    _check_name_list("nicknames", names["nicknames"])


def cross_check_hoods_names(rows, names):
    for i, r in enumerate(rows):
        gender, group, first, last, nick = r[0], r[12], r[13], r[14], r[15]
        grp = names["groups"][group]
        if first >= len(grp["female" if gender else "male"]):
            raise ValueError(f"hood {i}: first name index {first} is not in group {group}")
        if last >= len(grp["surnames"]):
            raise ValueError(f"hood {i}: surname index {last} is not in group {group}")
        if nick >= len(names["nicknames"]):
            raise ValueError(f"hood {i}: nickname index {nick} does not exist")


def names_text(names=None):
    import json
    names = names_table() if names is None else names
    validate_names(names)
    return json.dumps(names, separators=(",", ":")) + "\n"


ILLEGAL_COUNT = 15
# Keep the rackets in ambient::map_sample order: the street bank already plays a wheel,
# dice, ticker tape, coins, a ring bell and creaking beds at the corresponding sites.
ILLEGAL_NAMES = ["Back Room Game", "Roulette Den", "Tin Mint", "Dockside Racket", "Dice Parlour", "Courier Ring",
                 "Ticker Scam", "Loan Racket", "Cellar Still", "Back Alley Dice Den", "Quiet Lounge", "Boxing Cellar",
                 "Rooftop Club", "Smoke House", "Secret Lodging House"]
PHRASE_WORDS = ("the", "at the", "of the", "on the")
ILLEGAL_TEXT_MAX = 40
ILLEGAL_FIELDS = ("profit_group", "capacity_group", "running_cost_group", "land_value_min", "land_value_max",
                  "setup_time", "contents_kind", "populace_kind", "inherent_costs", "stock_value", "size_tiles",
                  "inherent_profit", "building_ref")
ILLEGAL_TAIL = ("union_kind", "capacity_value", "liquor_flag", "stolen_flag", "counterfeit_flag", "supplier_flag",
                "consumer_flag")
ILLEGAL_MAX = (255,) * 6 + (4,) + (255,) * 6
ILLEGAL_TAIL_MAX = (255, 255, 1, 1, 1, 1, 1)
ILLEGAL_MAX_SETUP = 65535
PROFIT_ROWS = 8
PROFIT_COLS = 6
PROFIT_MAX_ROWS = 64
PROFIT_MAX_COLS = 32
PROFIT_MAX_VALUE = 1000
RUNNING_COLUMNS_ASSUMED = 8


def illegal_economics_table():
    out = []
    for i in range(ILLEGAL_COUNT):
        lv_min = 20 + 8 * (i % 8)
        head = [i % 15, i % PROFIT_COLS, i % 8, lv_min, lv_min + 120, 2 + i % 5, i % 5, i % 4, 10 + 3 * (i % 7),
                5 + 2 * (i % 6), 1 + i % 3, i % 4, i % 8]
        # The weekly ledger (0x41A1D0) picks producers by id, then
        # checks the product flag. A destination also needs consumer
        # enabled. Use the cash businesses for fake notes,
        # and let the HQ accept all three kinds of raid proceeds.
        liquor = i in (8, 10, 12)
        stolen = i in (1, 7, 9, 10, 14)
        notes = i in (1, 2, 4, 10, 11, 14)
        supplier = i in (2, 8)
        consumer = not supplier and (liquor or stolen or notes)
        tail = [i % 4, 4 + i % 5, int(liquor), int(stolen), int(notes), int(supplier), int(consumer)]
        out.append({"name": ILLEGAL_NAMES[i], "head": head, "setup": 1000 + 500 * i, "tail": tail,
                    "phrases": _phrases(ILLEGAL_NAMES[i])})
    return out


def _check_text(what, s, limit):
    if not (1 <= len(s) <= limit and all(0x20 <= ord(c) < 0x7F for c in s) and s[0] not in " #" and not s.endswith(" ")):
        raise ValueError(f"{what} is not 1 to {limit} printable ASCII characters")


def validate_illegal_economics(recs):
    if len(recs) != ILLEGAL_COUNT:
        raise ValueError(f"illegal economics has {len(recs)} records, expected {ILLEGAL_COUNT}")
    for i, r in enumerate(recs):
        _check_text(f"illegal economics record {i}: the name", r["name"], ILLEGAL_TEXT_MAX)
        for name, v, hi in zip(ILLEGAL_FIELDS, r["head"], ILLEGAL_MAX):
            if not 0 <= v <= hi:
                raise ValueError(f"illegal economics record {i}: {name} is {v}, expected 0 to {hi}")
        if len(r["head"]) != len(ILLEGAL_FIELDS) or len(r["tail"]) != len(ILLEGAL_TAIL):
            raise ValueError(f"illegal economics record {i} has the wrong number of fields")
        if r["head"][3] > r["head"][4]:
            raise ValueError(f"illegal economics record {i}: land_value_min {r['head'][3]} is above land_value_max")
        if not 0 <= r["setup"] <= ILLEGAL_MAX_SETUP:
            raise ValueError(f"illegal economics record {i}: setup_cost is {r['setup']}, expected 0 to {ILLEGAL_MAX_SETUP}")
        for name, v, hi in zip(ILLEGAL_TAIL, r["tail"], ILLEGAL_TAIL_MAX):
            if not 0 <= v <= hi:
                raise ValueError(f"illegal economics record {i}: {name} is {v}, expected 0 to {hi}")
        if len(r["phrases"]) != 5:
            raise ValueError(f"illegal economics record {i} has {len(r['phrases'])} phrases, expected 5")
        for k, ph in enumerate(r["phrases"]):
            _check_text(f"illegal economics record {i}: phrase {k}", ph, ILLEGAL_TEXT_MAX)


def cross_check_illegal(recs, income_columns, running_columns, profit_cols):
    for i, r in enumerate(recs):
        if r["head"][0] >= income_columns:
            raise ValueError(f"illegal economics record {i} has profit group {r['head'][0]} but the income groups table has {income_columns} columns")
        if r["head"][12] >= running_columns:
            raise ValueError(f"illegal economics record {i} has building reference {r['head'][12]} but the running costs table has {running_columns} columns")
        if r["head"][1] >= profit_cols:
            raise ValueError(f"illegal economics record {i} has capacity group {r['head'][1]} but the illegal profit table has {profit_cols} columns")


def illegal_economics_text(recs=None, income_columns=INCOME_COLUMNS, profit_cols=PROFIT_COLS):
    recs = illegal_economics_table() if recs is None else recs
    validate_illegal_economics(recs)
    cross_check_illegal(recs, income_columns, RUNNING_COLUMNS_ASSUMED, profit_cols)
    lines = ["# Invented illegal business types: name, thirteen bytes (profit group, capacity group, running cost group,",
             "# land value min and max, set-up time, contents, populace, inherent costs, stock value, size, inherent",
             "# profit, building reference), set-up cost, seven bytes (union, capacity, five goods flags), five phrases.",
             "# Generated by tools/make_data_pack.py from a simple rule; not original data."]
    for i, r in enumerate(recs):
        lines += [f"# type {i}", r["name"], " ".join(map(str, r["head"])), str(r["setup"]), " ".join(map(str, r["tail"]))]
        lines += r["phrases"]
    return "\n".join(lines) + "\n"


def illegal_profit_table():
    return [[80 + 20 * c + 20 * (PROFIT_ROWS - 1 - r) for c in range(PROFIT_COLS)] for r in range(PROFIT_ROWS)]


def validate_illegal_profit(rows):
    if not 1 <= len(rows) <= PROFIT_MAX_ROWS:
        raise ValueError(f"illegal profit rows is {len(rows)}, expected 1 to {PROFIT_MAX_ROWS}")
    cols = len(rows[0])
    if not 1 <= cols <= PROFIT_MAX_COLS:
        raise ValueError(f"illegal profit columns is {cols}, expected 1 to {PROFIT_MAX_COLS}")
    for i, row in enumerate(rows):
        if len(row) != cols:
            raise ValueError(f"illegal profit row {i} has {len(row)} cells, expected {cols}")
        for j, v in enumerate(row):
            if not 0 <= v <= PROFIT_MAX_VALUE:
                raise ValueError(f"illegal profit row {i} column {j} is {v}, expected 0 to {PROFIT_MAX_VALUE}")


def illegal_profit_text(rows=None):
    rows = illegal_profit_table() if rows is None else rows
    validate_illegal_profit(rows)
    head = ["# Invented illegal profit table: rows (businesses present, row r is r + 1) and columns (capacity group),",
            "# then one line per row; profit ratio times 100. Generated by tools/make_data_pack.py from a simple rule;",
            "# not original data.", f"{len(rows)} {len(rows[0])}"]
    return "\n".join(head + [" ".join(map(str, r)) for r in rows]) + "\n"


CRIME_COUNT = 61
CRIME_MAX_TIME = 12000
CRIME_TEXT_MAX = 31
CRIME_BYTES = ("suspicion_byte", "sentence_byte", "investigation_byte", "risk_public", "risk_private", "ai_priority")


# CRIME rule crime-v4 (stage 5 step 7, docs/status/stage5-step7.md). The record index is the order type, so the rule
# is by role: 'N' plain order (no crime), 'M' minor crime, 'V' violent crime, 'R' racket upkeep (records 44 to 60).
CRIME_MINOR = (7, 17, 18, 19, 31, 34, 37, 41)
CRIME_VIOLENT = (20, 21, 23, 24, 25, 26, 27, 28)
CRIME_RACKETS = tuple(range(44, 61))
# order time in ticks (12000 is the week). Orders that walk an area add this per block (collect), per building
# (explore) or per tile (recruit, extort, intimidate) to the walking time, so those are small; the rest is the whole order.
CRIME_TIME = {0: 12000, 1: 900, 2: 900, 3: 300, 4: 900, 5: 600, 6: 600, 7: 100, 8: 600, 9: 900, 10: 900, 11: 600,
              12: 20, 13: 900, 14: 900, 15: 60, 16: 300, 17: 900, 18: 60, 19: 60, 20: 1500, 21: 1200, 22: 3000,
              23: 2400, 24: 1200, 25: 900, 26: 1200, 27: 900, 28: 900, 29: 3000, 30: 900, 31: 900, 32: 900, 33: 600,
              34: 600, 35: 900, 36: 1200, 37: 600, 38: 12000, 39: 600, 40: 900, 41: 12000, 42: 600, 43: 600}
# Only the goto (its plan time is the week whatever this says) and the lawyer's two week-long jobs (38 and 41, the
# lawyer card checks that they take the whole week) use 12000: the plan check gives every plan whose time is the week
# a squad of its own, so a week-long time on an order a gang uses a lot starves its plans of men (rule crime-v2 gave
# the guard, own-business, stand, patrol, wait and racket orders 12000 and the AI could no longer expand).
CRIME_RACKET_TIME = 900
# (manpower, max manpower); plain default (1, 3), rackets (2, 3)
CRIME_MEN = {0: (1, 2), 1: (2, 4), 4: (1, 2), 7: (2, 4), 9: (1, 2), 12: (1, 2), 17: (1, 2), 18: (2, 4), 19: (2, 4),
             20: (3, 5), 21: (4, 6), 22: (1, 2), 23: (3, 5), 24: (3, 6), 25: (1, 2), 26: (1, 2), 27: (2, 4), 28: (1, 2),
             29: (1, 2), 31: (2, 4)}
# (suspicion, sentence, investigation weeks) of the crimes; a hood gains suspicion only from 60 up
CRIME_RECORD = {7: (60, 1, 1), 17: (60, 1, 1), 18: (70, 2, 2), 19: (60, 1, 1), 31: (60, 1, 1), 34: (70, 2, 2),
                37: (70, 2, 3), 41: (65, 2, 2), 20: (90, 4, 3), 21: (80, 3, 2), 23: (70, 2, 2), 24: (70, 2, 2),
                25: (100, 4, 3), 26: (120, 4, 4), 27: (60, 1, 1), 28: (90, 3, 2)}
CRIME_RISK = {"N": (0, 0), "M": (20, 10), "V": (50, 25), "R": (15, 5)}
# the AI's job priority, lower first: racket upkeep 10, setting up and keeping businesses 15, the protection and
# recruiting rounds 20, plain orders 30, violent crimes 40
CRIME_PRIORITY = {"R": 10, "V": 40, "N": 30, "M": 25, 1: 15, 2: 15, 5: 15, 6: 15, 9: 15, 7: 20, 15: 20, 17: 20, 18: 20, 19: 20}


# LogMessage::text adds "order" after this name. These are the order IDs in
# docs/player/order-skills.md, not the categories on the lieutenant's card.
ORDER_NAMES = (
    "Move out", "Stand watch", "Take charge", "Target attack", "Hold still", "Change dues",
    "Buy property", "Collect dues", "Give funds", "Open shop", "Arrange meeting", "Meet spy",
    "Scout area", "Stay hidden", "Patrol area", "Find recruits", "Return to HQ", "Offer bribe",
    "Demand dues", "Apply pressure", "Take hostage", "Raid premises", "Spy mission", "Lay ambush",
    "Beat up", "Plant bomb", "Kill target", "Wreck premises", "Start fire", "Follow target",
    "Wait here", "Ship goods", "Escort captive", "Investigate case", "Collect body", "Court escort",
    "Check books", "Hide income", "Hire police", "Go legal", "Seek office", "Pay officials",
    "Return to crime", "Quit race",
)


def crime_table():
    out = []
    for i in range(CRIME_COUNT):
        role = "R" if i in CRIME_RACKETS else "V" if i in CRIME_VIOLENT else "M" if i in CRIME_MINOR else "N"
        if role == "R":
            sus, sen, inv = 60 + 5 * (i % 4), 1, 2
        else:
            sus, sen, inv = CRIME_RECORD.get(i, (0, 0, 0))
        men = (2, 3) if role == "R" else CRIME_MEN.get(i, (1, 3))
        risk = CRIME_RISK[role]
        out.append({"time": CRIME_RACKET_TIME if role == "R" else CRIME_TIME[i], "men_min": men[0], "men_max": men[1],
                    "extra": [sus, sen, inv, risk[0], risk[1], CRIME_PRIORITY.get(i, CRIME_PRIORITY[role])],
                    "name": "Run racket" if role == "R" else ORDER_NAMES[i], "paper": "0"})
    return out


def validate_crime(recs):
    if len(recs) != CRIME_COUNT:
        raise ValueError(f"crime has {len(recs)} records, expected {CRIME_COUNT}")
    for i, r in enumerate(recs):
        if not 1 <= r["time"] <= CRIME_MAX_TIME:
            raise ValueError(f"crime record {i}: order_time is {r['time']}, expected 1 to {CRIME_MAX_TIME}")
        if not 1 <= r["men_min"] <= 255:
            raise ValueError(f"crime record {i}: manpower_min is {r['men_min']}, expected 1 to 255")
        if not r["men_min"] <= r["men_max"] <= 255:
            raise ValueError(f"crime record {i}: manpower_max is {r['men_max']}, expected {r['men_min']} to 255")
        if len(r["extra"]) != len(CRIME_BYTES):
            raise ValueError(f"crime record {i} has the wrong number of byte fields")
        for name, v in zip(CRIME_BYTES, r["extra"]):
            if not 0 <= v <= 255:
                raise ValueError(f"crime record {i}: {name} is {v}, expected 0 to 255")
        _check_text(f"crime record {i}: the crime string", r["name"], CRIME_TEXT_MAX)
        _check_text(f"crime record {i}: the paper_text string", r["paper"], CRIME_TEXT_MAX)


def crime_text(recs=None):
    recs = crime_table() if recs is None else recs
    validate_crime(recs)
    lines = ["# Invented order types: order time (12000 = all week), manpower, max manpower, suspicion, sentence,",
             "# investigation, risk (public), risk (private), AI priority; then the crime string and the newspaper",
             "# string (0 = none). Generated by tools/make_data_pack.py from a simple rule; not original data."]
    for i, r in enumerate(recs):
        lines += [f"# order type {i}", " ".join(map(str, [r["time"], r["men_min"], r["men_max"]] + r["extra"])), r["name"], r["paper"]]
    return "\n".join(lines) + "\n"


MARKET_ENTRIES = 40
MARKET_MAX_ENTRIES = 64
MARKET_FACTOR = 100
REDUCTION_KINDS = ("fire", "bomb", "kill", "kidnap", "robbery")
REDUCTION_VALUE = 16


def market_share_table():
    return [(n, MARKET_FACTOR) for n in range(1, MARKET_ENTRIES + 1)]


def validate_market_share(rows):
    if not 1 <= len(rows) <= MARKET_MAX_ENTRIES:
        raise ValueError(f"market share entries is {len(rows)}, expected 1 to {MARKET_MAX_ENTRIES}")
    for i, (number, factor) in enumerate(rows):
        if number != i + 1:
            raise ValueError(f"market share entry {i} number owned is {number}, expected {i + 1} to {i + 1}")
        if not 1 <= factor <= 255:
            raise ValueError(f"market share entry {i} factor is {factor}, expected 1 to 255")


def market_share_text(rows=None):
    rows = market_share_table() if rows is None else rows
    validate_market_share(rows)
    head = ["# Invented market share: entry count, then one line per count of businesses owned: that number and the",
            "# percentage of the full cost. Generated by tools/make_data_pack.py from a simple rule (a flat 100: no volume",
            "# effect); not original data.", str(len(rows))]
    return "\n".join(head + [f"{n} {f}" for n, f in rows]) + "\n"


def land_value_reductions_table():
    return [REDUCTION_VALUE] * len(REDUCTION_KINDS)


def validate_land_value_reductions(vals):
    if len(vals) != len(REDUCTION_KINDS):
        raise ValueError(f"land value reductions has {len(vals)} numbers, expected {len(REDUCTION_KINDS)}")
    for kind, v in zip(REDUCTION_KINDS, vals):
        if not 0 <= v <= 255:
            raise ValueError(f"land value reduction for {kind} is {v}, expected 0 to 255")


def land_value_reductions_text(vals=None):
    vals = land_value_reductions_table() if vals is None else vals
    validate_land_value_reductions(vals)
    head = ["# Invented land value reductions: fires, bombs, kills, kidnaps, robberies. Generated by",
            "# tools/make_data_pack.py from a simple rule (one land value band each); not original data."]
    return "\n".join(head + [str(v) for v in vals]) + "\n"


STREET_VERTICAL_MIN = 81
STREET_HORIZONTAL_MIN = 65
STREET_MAX_LIST = 1024
STREET_MAX_NAME = 17
TREES = ["Oak", "Elm", "Ash", "Birch", "Cedar", "Maple", "Pine", "Willow", "Alder", "Aspen", "Beech", "Cherry", "Hazel",
         "Holly", "Juniper", "Larch", "Linden", "Poplar", "Rowan", "Spruce", "Walnut", "Yew", "Laurel", "Hickory",
         "Sycamore", "Chestnut", "Cypress", "Hawthorn", "Mulberry", "Sequoia", "Magnolia", "Dogwood", "Fir", "Teak",
         "Olive", "Palm", "Plum", "Pear", "Apple", "Lemon", "Hemlock", "Sumac", "Tamarack", "Locust", "Basswood",
         "Redwood", "Ironwood", "Boxwood"]
LANDFORMS = ["Granite", "Flint", "Slate", "Marble", "Quartz", "Basalt", "Cobble", "Gravel", "Pebble", "Boulder", "Ridge",
             "Summit", "Bluff", "Canyon", "Mesa", "Prairie", "Meadow", "Valley", "Harbor", "Lagoon", "Marsh", "Delta",
             "Cove", "Dune", "Glen", "Hollow", "Knoll", "Moor", "Heath", "Fen", "Brook", "Creek", "Spring", "Falls",
             "Rapids", "Shoal", "Island", "Peninsula", "Cliff", "Orchard"]
BIRDS = ["Heron", "Falcon", "Osprey", "Sparrow", "Finch", "Plover", "Swift", "Raven", "Kestrel", "Martin", "Thrush",
         "Linnet", "Egret", "Pelican", "Curlew", "Bunting"]
STREETS_PROVENANCE = ("Generated by tools/make_data_pack.py, rule streets-v1: tree, landform and bird words and "
                      "ordinals written for this project, no external list and no original data.")


def ordinal(n):
    suffix = "th" if 11 <= n % 100 <= 13 else {1: "st", 2: "nd", 3: "rd"}.get(n % 10, "th")
    return f"{n}{suffix}"


def streets_table():
    return {"provenance": STREETS_PROVENANCE,
            "vertical": [t + " Ave" for t in TREES] + [w + " Rd" for w in LANDFORMS],
            "horizontal": [ordinal(n) + " St" for n in range(1, 65)] + [b + " St" for b in BIRDS]}


def _check_street_list(what, lst, minimum):
    if not minimum <= len(lst) <= STREET_MAX_LIST:
        raise ValueError(f"streets: the {what} list has {len(lst)} entries, expected {minimum} to {STREET_MAX_LIST}")
    seen = set()
    for i, n in enumerate(lst):
        if not (1 <= len(n) <= STREET_MAX_NAME and n[0].isascii() and n[0].isalnum() and not n.endswith(" ")
                and "  " not in n and all((c.isascii() and c.isalnum()) or c in " '-." for c in n)):
            raise ValueError(f"streets: the {what} list entry {i} is not a street name")
        if n.lower() in seen:
            raise ValueError(f"streets: the {what} list entry {i} repeats an earlier entry")
        seen.add(n.lower())


def validate_streets(st):
    if not st.get("provenance", "").strip():
        raise ValueError("streets: the provenance field must say where the words come from")
    _check_street_list("vertical", st["vertical"], STREET_VERTICAL_MIN)
    _check_street_list("horizontal", st["horizontal"], STREET_HORIZONTAL_MIN)


def streets_text(st=None):
    import json
    st = streets_table() if st is None else st
    validate_streets(st)
    return json.dumps(st, separators=(",", ":")) + "\n"


# ---- CONSTANTS (stage 5 step 6, routed in step 7, see docs/status/stage5-step6.md and stage5-step7.md) -----------------------------
# A knob sheet of ten numbers expands by fixed rules into the 138 numbers. Nothing below is an original value.
# The field names and their order are the project's own `GLOBALS` of crates/formats/src/tables/constants.rs, read from
# that source at run time (this tool lives in the same tree); the rules below address the fields by position.
CONSTANTS_KNOBS = {  # name: (default, low, high), a mid-difficulty default
    "population": (32 * 62, 100, 8000),    # civilians
    "police": (5, 1, 10),               # police strength, 1 weak .. 10 strong
    "money": (5000, 1000, 50000),       # starting money, dollars
    "fear_level": (90, 0, 200),         # base fear level of people (0 none)
    "hostility_level": (70, 0, 200),    # base hostility level of people
    "bribe": (100, 10, 1000),           # bribe price unit, dollars
    "court": (50, 0, 100),              # court severity
    "suspicion_rate": (50, 0, 100),     # suspicion rate
    "recruit": (50, 0, 100),            # recruit difficulty, 0 easy .. 100 hard
    "election": (20, 5, 100),           # election cost, percent of the land value
}
PERSON_TYPES = 13
ATTORNEY, JUDGE = 8, 9  # positions among the 13 person types
# offsets from the level knob, by person type position (authority is less afraid, criminals more hostile)
# 0x5A2CD0 adds the owner fear roll to hostility. Offset the default
# level so owners roll a small increment, not a second full level.
# Civilian_init (0x5D1FB0) also adds fear to hostility. With the default
# knob, 20 of 96 rolls clear Common and 4 clear Standard (gap > 16).
FEAR_OFFSETS = [-90, -110, -20, -10, -40, -50, -50, -60, -20, -40, -30, -10, -10]
HOSTILITY_OFFSETS = [-10, -20, 30, 20, 30, 40, 40, 50, 10, 20, 10, 10, -20]
SQUEAL_OFFSETS = [-10, 0, -30, -20, 20, 30, 40, 50, 10, 20, 10, 30, 0]
ATTITUDE_RANGE = 32
# bribe targets in file order with the weight (tenths of the price unit); a case price is twice the plain price, the
# targets are: owner case, owner, informer, attorney case, attorney, judge case, judge, mayor, people case, people,
# police case, police, religious leader, reporter, police chief
BRIBE_WEIGHTS = [10, 5, 3, 40, 20, 60, 30, 60, 4, 2, 20, 10, 8, 10, 40]
FIRST_ATTITUDE = 10  # position of the first attitude pair (after the ten counts)
FIRST_BRIBE = FIRST_ATTITUDE + 3 * PERSON_TYPES * 2 + 2  # after the 78 attitude numbers and the loyalty pair
PATROL_UNIT = 355 * 100  # the allocation rule divides by this over the patrol percentage


def constants_names():
    """The 138 field names in file order, from the `GLOBALS` array of the Rust source."""
    import re
    src = pathlib.Path(__file__).resolve().parents[1] / "crates/formats/src/tables/constants.rs"
    block = src.read_text(encoding="utf-8")
    block = block[block.index("pub const GLOBALS"):]
    names = re.findall(r'\("(\w+)", 0x[0-9A-F]+\)', block)[:138]
    if len(names) != 138:
        raise ValueError("could not read the 138 constants names from constants.rs")
    return names


CITY_BLOCKS = 40 * 32
MONEY_CAP = 1_000_000


def constants_limit(name, names=None):
    """The engine's pack limit of one number (crates/formats/src/tables/constants.rs `pack_limit`)."""
    fixed = {"civilians": (12, 8 * CITY_BLOCKS), "judges": (1, 32), "attorneys": (1, 32),
             "police": (1, CITY_BLOCKS // 2), "fbi_agents": (0, 255), "start_hoods": (2, 50),
             "start_businesses": (1, 50), "start_explosives": (0, 255), "start_vehicles": (0, 64),
             "start_money": (0, 10 * MONEY_CAP), "election_min_blocks": (1, CITY_BLOCKS),
             "election_cost_divisor": (1, MONEY_CAP), "police_patrol_divisor": (1, MONEY_CAP),
             "suspicion_accountant_divisor": (1, MONEY_CAP), "order_time_location": (1, 12000),
             "order_time_block": (1, 12000), "order_time_block_visit_location": (1, 12000),
             "split_loyalty_threshold": (0, 255), "split_hostility_fear_threshold": (0, 255),
             "recruit_intelligence_add": (0, 255), "recruit_gang_size_add_average": (0, 255),
             "recruit_gang_size_add_highest": (0, 255), "court_investigator_squeal_add": (0, 255),
             "court_loyalty_add": (0, 255)}
    if name in fixed:
        return fixed[name]
    if name.endswith("_range"):
        return (1, 256)
    if name.endswith("_bribe_base"):
        return (0, MONEY_CAP)
    if name.endswith("_base"):
        # The second fear pair is the civilian increment.
        if name == (names or constants_names())[FIRST_ATTITUDE + 3]:
            return (-255, 255)
        return (0, 255)
    if "bribe" in name and name.endswith("_multiplier"):
        return (0, 100_000)
    return (0, 100_000)


def constants_knobs(knobs=None):
    out = {k: v[0] for k, v in CONSTANTS_KNOBS.items()}
    for k, v in (knobs or {}).items():
        if k in ECONOMY_KNOBS:
            continue  # a knob of the economy families
        if k not in CONSTANTS_KNOBS:
            raise ValueError(f"unknown knob {k}; known: {', '.join(list(CONSTANTS_KNOBS) + list(ECONOMY_KNOBS))}")
        out[k] = int(v)
    for k, (_, lo, hi) in CONSTANTS_KNOBS.items():
        if not lo <= out[k] <= hi:
            raise ValueError(f"knob {k} is {out[k]}, expected {lo} to {hi}")
    return out


def constants_table(knobs=None):
    """The 138 numbers, `{name: value}` in file order, from the ten knobs by the rules in docs/status/stage5-step6.md."""
    k = constants_knobs(knobs)
    names = constants_names()
    v = [0] * 138
    v[0] = k["population"]                       # civilians
    v[1] = 1 + k["population"] // 500            # judges
    v[2] = 1 + k["population"] // 400            # attorneys
    v[3] = min(50, 2 + k["money"] // 1500)       # starting hoods
    v[4] = min(255, k["money"] // 2500)          # starting explosives
    v[5] = min(50, 1 + k["money"] // 5000)       # starting businesses
    v[6] = (v[3] + 1) // 2                       # starting vehicles
    v[7] = k["money"]                            # money at the start
    # Sweep cars (0x576F50) take up to sixteen teams of four. The mayor
    # then applies the patrol percentage to at most 100 available officers
    # (0x577450). Budget that pool separately from guards and case work so
    # the strength knob does not reduce both the pool and its percentage.
    # Three relief shifts and a flexible reserve for investigations.
    v[8] = 16 * 4 + 100 + 3 * 64 + 20 * k["police"]
    # Allow two simultaneous raids per gang (a leader and up to seven
    # members, 0x4F6ED0) plus investigators from the same federal pool.
    v[9] = 4 * 2 * (1 + 7) + k["police"]
    court = k["court"] - 50
    levels = [k["fear_level"], k["hostility_level"], (k["hostility_level"] - k["fear_level"]) // 2 + 40]
    offsets = [FEAR_OFFSETS, HOSTILITY_OFFSETS, SQUEAL_OFFSETS]
    for kind in range(3):
        for t in range(PERSON_TYPES):
            off = offsets[kind][t]
            if kind == 1 and t == JUDGE:
                off += court // 2
            if kind == 1 and t == ATTORNEY:
                off += court // 4
            at = FIRST_ATTITUDE + (kind * PERSON_TYPES + t) * 2
            span = ATTITUDE_RANGE
            if kind == 0 and t == 0:
                span = 8
            elif kind == 0 and t == 1:
                span = 96
            floor, _ = constants_limit(names[at + 1], names)
            v[at] = span
            v[at + 1] = max(floor, min(256 - span, levels[kind] + off))
    loyalty = FIRST_ATTITUDE + 3 * PERSON_TYPES * 2
    v[loyalty], v[loyalty + 1] = 128, 100 - k["recruit"] // 2
    for n, w in enumerate(BRIBE_WEIGHTS):
        v[FIRST_BRIBE + 2 * n] = k["bribe"] * w // 10
        v[FIRST_BRIBE + 2 * n + 1] = k["bribe"] * w // 2
    rest = FIRST_BRIBE + 2 * len(BRIBE_WEIGHTS)
    assert names[rest].startswith("election_min") and rest + 18 == 138, "the field order changed"
    (v[rest], v[rest + 1], v[rest + 2], v[rest + 3], v[rest + 4], v[rest + 5], v[rest + 6], v[rest + 7], v[rest + 8],
     v[rest + 9], v[rest + 10], v[rest + 11], v[rest + 12], v[rest + 13], v[rest + 14], v[rest + 15], v[rest + 16],
     v[rest + 17]) = (
        5 * k["election"],                       # election minimum blocks
        max(1, 100 // k["election"]),            # election cost divisor
        k["court"] // 5,                         # court: investigator squeal add
        k["court"] // 10,                        # court: loyalty add
        2 + k["court"] // 25,                    # court: case against multiplier
        1 + (100 - k["court"]) // 50,            # court: case for multiplier
        v[loyalty + 1] - 20,                     # gang split: loyalty threshold
        k["hostility_level"],                    # gang split: hostility minus fear threshold
        600, 1200, 300,                          # the three order times
        20 * k["suspicion_rate"],                # suspicion: base of illegal income
        max(1, 150 - k["suspicion_rate"]),       # suspicion: accountant divisor
        max(1, k["suspicion_rate"] // 10),       # suspicion: increase multiplier
        PATROL_UNIT // (4 * k["police"]),        # police patrol divisor
        60 - k["recruit"] // 2,                  # recruit: intelligence add
        40 - k["recruit"] // 5,                  # recruit: gang size add (average)
        50 - k["recruit"] // 5,                  # recruit: gang size add (highest)
    )
    return dict(zip(names, v))


def validate_constants(vals):
    names = constants_names()
    if list(vals) != names:
        raise ValueError(f"constants must be the 138 numbers {names[0]} to {names[-1]} in file order")
    for n, x in vals.items():
        lo, hi = constants_limit(n, names)
        if not lo <= x <= hi:
            raise ValueError(f"constants: {n} is {x}, expected {lo} to {hi}")
    for n in names:
        if n.endswith("_range"):
            stem = n[: -len("_range")]
            if vals[stem + "_base"] + vals[n] > 256:
                raise ValueError(f"constants: {stem} base {vals[stem + '_base']} plus range {vals[n]} is above 256")


def constants_text(vals=None, knobs=None):
    vals = constants_table(knobs) if vals is None else vals
    validate_constants(vals)
    head = ["# Invented constants: 138 numbers in the engine's order, expanded from a ten-number knob sheet by",
            "# tools/make_data_pack.py (docs/status/stage5-step6.md); not original data."]
    return "\n".join(head + [f"# {n}\n{x}" for n, x in vals.items()]) + "\n"



# ---- ECONOMICS, RUNNING_COSTS, EMPTY_LAND_COST (stage 5 step 8, docs/status/stage5-step8.md) -----------------------
# A business list of the same shape as the engine's template (the group sizes, the record numbers the code names, see
# docs/status/stage5-step6.md section 1), with our own generic period trades as names and numbers from three knobs.
# Business::apply_numbers leaves the structural columns alone. Keep the
# independent scenario and text in sync; mixed games keep their own structure.
ECONOMY_KNOBS = {  # name: (default, low, high)
    "econ_price": (100, 10, 1000),       # set-up cost unit, dollars
    "econ_capacity": (33, 1, 100),       # buildings per average trade (city capacity / 64)
    "econ_profit": (100, 1, 100),         # inherent weekly profit of an average trade, dollars (a byte, up to 2.25 times)
    "econ_income": (200, 10, 5000),      # income table: percent of the base income of the dearer profit groups
    "econ_protection": (40, 0, 100),     # protection money of an average trade (the record's protection value)
    "cost_fraction": (50, 1, 200),       # running cost of a building as a percentage of a middling income
    "land_multiple": (2, 1, 20),         # price of empty land as a multiple of the cheapest set-up cost
}
ECON_GROUPS = [117, 33, 1, 1, 1, 3, 14, 1]  # file group ids 0 to 7: commercial, industrial, empty land, residential, warehouse, charity, municipal, interactive residential
LANDMARKS_COMMERCIAL = (0x1F, 0x43, 0x44)
LANDMARKS_INDUSTRIAL = (0x7C, 0x8B, 0x8E)
SIZE3 = (0x4, 0x5, 0xF, 0x13, 0x1A, 0x30, 0x47, 0x49, 0x4F, 0x5F, 0x60, 0x66, 0x67, 0x6E)
RUNNING_COLUMNS = 8
TIER_CAPACITY = [20, 15, 10, 10, 6, 4]   # tenths of the average trade's capacity, by tier (record % 6)
TIER_PROFIT = [15, 12, 10, 10, 8, 5]     # tenths of the average trade's profit
TIER_PRICE = [2, 3, 4, 5, 6, 8]          # set-up cost in price units


def economy_knobs(knobs=None):
    out = {k: v[0] for k, v in ECONOMY_KNOBS.items()}
    for k, v in (knobs or {}).items():
        if k in ECONOMY_KNOBS:
            out[k] = int(v)
        elif k not in CONSTANTS_KNOBS:
            raise ValueError(f"unknown knob {k}; known: {', '.join(list(CONSTANTS_KNOBS) + list(ECONOMY_KNOBS))}")
    for k, (_, lo, hi) in ECONOMY_KNOBS.items():
        if not lo <= out[k] <= hi:
            raise ValueError(f"knob {k} is {out[k]}, expected {lo} to {hi}")
    return out


def _phrases(name):
    """The five phrases of a business: the name after "a" / "an", "the", "at the", "of the", "on the"."""
    return [("an " if name[0] in "AEIOU" else "a ") + name] + [f"{w} {name}" for w in PHRASE_WORDS]


def _site_police(group, subtype):
    role = ROLES[sum(ECON_GROUPS[:group]) + subtype]
    if not role.beat:
        return (0, 0, 0, 0, 0, 0)
    # Police_item_list (0x579AB0) only tracks selected subtypes. Give
    # these landmarks and civic sites a beat even during quiet weeks,
    # with room for a second officer after trouble (0x575F40).
    return (role.guards, role.guards + 1, 1, 2, *role.squads)


def _shop_goods(rec):
    # GoodsLedger_recalc_capacity (0x41A1D0) needs legitimate outlets.
    outlet = ROLES[rec].outlet
    liquor, stolen, notes = (outlet == kind for kind in ("liquor", "resale", "notes"))
    return [int(liquor), int(stolen), int(notes), 0, int(liquor or stolen or notes)]


def economics_table(knobs=None):
    """The 171 records, a list of dicts in file order (groups 0 to 7), from the three economy knobs."""
    k = economy_knobs(knobs)
    recs = []
    first = [sum(ECON_GROUPS[:g]) for g in range(8)]
    for g, n in enumerate(ECON_GROUPS):
        for i in range(n):
            rec = first[g] + i
            name = ROLES[rec].name
            tier = rec % 6
            landmark = rec in LANDMARKS_COMMERCIAL or rec in LANDMARKS_INDUSTRIAL
            if g == 0:
                weight = 2 if landmark else (5 if rec in SIZE3 else TIER_CAPACITY[tier])
                cc = 64 * max(1, k["econ_capacity"] * weight // 10)
                profit = k["econ_profit"] * TIER_PROFIT[tier] // 10
                setup = k["econ_price"] * TIER_PRICE[tier] * (3 if landmark else 1)
                size = 8 if rec in LANDMARKS_COMMERCIAL else 3 if rec in SIZE3 else 1
            elif g == 1:
                # Industrial sites occupy a whole block. One trade in six
                # can support a second plant before storage takes over.
                plants = 2 if i % 6 == 0 else 1
                cc = 64 * max(1, k["econ_capacity"] * plants // ECON_GROUPS[1])
                profit = k["econ_profit"] * 3 * TIER_PROFIT[tier] // 20
                setup = k["econ_price"] * 6 * TIER_PRICE[tier]
                size = 9
            elif g == 7:
                cc, profit, setup, size = 64 * 480, min(255, k["econ_profit"] * 5 // 2), k["econ_price"], 1  # a house earns what a gang's HQ lives on
            elif g == 2:
                cc, profit, setup, size = 64, 0, k["econ_price"] * 5, 1
            else:
                cc, profit, setup, size = 64, k["econ_profit"] // 2, k["econ_price"] * 6, 1
            # Economy_new reserves four type-0x39 corners. Each needs
            # one municipal site before 0x553840 lays the pavement ring.
            if g == 6 and i == 11:
                cc = 4 * 64
            pg = FIRST_TRADE_GROUP + tier if g in (0, 1) else 6 + rec % 3
            if g == 7:
                pg = HOUSE_GROUP
            # All works can use the freight district, including its
            # low-value fringe. Retail trades specialise by land band.
            lv_min = (rec * 11) % 120 if g == 0 else 0
            lv_max = lv_min + 136 if g == 0 else 255
            if g == 1:
                lv_max = 168 + 16 * (i % 5)
            # Ordinary shops cluster around the base fee. Premium sites
            # carry a capital surcharge, highest for large factories.
            fee = k["econ_protection"] * (4, 5, 6)[rec % 3] // 5
            if g == 1 or landmark:
                fee = k["econ_protection"] * setup // (4 * k["econ_price"])
            goods = _shop_goods(rec)
            # Room for one truckload of notes at a warehouse, a quarter
            # of that in a shop. Bulky goods share ten crates per unit.
            storage = 8 if g == 4 else 2 if any(goods) else 0
            # For shops and factories the tier sets a placement limit, not
            # guaranteed demand. Zero capacity tells the builder to use
            # actual supply before it books the first week's profits.
            if g in (0, 1):
                cc, ccmin, ccmax = 0, 0, cc
            else:
                ccmin, ccmax = cc * 7 // 10, cc * 13 // 10
            recs.append({"group": g, "name": name, "goods": goods, "storage": storage, "police": _site_police(g, i),
                         "pg": pg, "cc": cc, "ccmin": ccmin,
                         "ccmax": ccmax, "rcg": rec % RUNNING_COLUMNS, "lvmin": lv_min,
                         "lvmax": lv_max, "time": 1 + rec % 5,
                         "float": setup // 2, "prot": fee, "size": size, "ic": profit // 5,
                         "sv": 5 + 2 * tier, "ip": profit, "bref": rec % RUNNING_COLUMNS, "setup": setup})
    return recs


ECON_BYTE_FIELDS = ("pg", "rcg", "lvmin", "lvmax", "time", "ic", "sv", "ip", "bref")


def validate_economics(recs):
    if len(recs) != sum(ECON_GROUPS):
        raise ValueError(f"economics has {len(recs)} records, expected {sum(ECON_GROUPS)}")
    first = [sum(ECON_GROUPS[:g]) for g in range(8)]
    for i, r in enumerate(recs):
        at = f"economics record {i}"
        _check_text(f"{at}: the name", r["name"], 31)
        for f in ECON_BYTE_FIELDS:
            if not 0 <= r[f] <= 255:
                raise ValueError(f"{at}: {f} is {r[f]}, expected 0 to 255")
        if r["lvmin"] > r["lvmax"]:
            raise ValueError(f"{at}: lvmin {r['lvmin']} is above lvmax {r['lvmax']}")
        if not r["ccmin"] <= r["cc"] <= r["ccmax"]:
            raise ValueError(f"{at}: cc {r['cc']} is outside {r['ccmin']} to {r['ccmax']}")
        for f in ("cc", "ccmin", "ccmax", "float", "setup"):
            if not 0 <= r[f] <= 1_000_000:
                raise ValueError(f"{at}: {f} is {r[f]}, expected 0 to 1000000")
        if not 0 <= r["size"] <= 9:
            raise ValueError(f"{at}: size is {r['size']}, expected 0 to 9")
    for g in (2, 3, 4, 7):
        if ECON_GROUPS[g] != 1:
            raise ValueError(f"economics group {g} must have exactly 1 record")
    if ECON_GROUPS[5] < 3 or ECON_GROUPS[6] < 3:
        raise ValueError("economics groups 5 and 6 need at least 3 records")
    if ECON_GROUPS[6] <= 11 or recs[first[6] + 11]["cc"] < 4 * 64:
        raise ValueError("economics needs room for all four municipal corners")
    if any(m >= ECON_GROUPS[0] for m in LANDMARKS_COMMERCIAL + SIZE3):
        raise ValueError("economics: a commercial record the code names does not exist")
    if any(not ECON_GROUPS[0] <= m < ECON_GROUPS[0] + ECON_GROUPS[1] for m in LANDMARKS_INDUSTRIAL):
        raise ValueError("economics: an industrial landmark record the code names does not exist")
    return first


def economics_text(recs=None, knobs=None):
    recs = economics_table(knobs) if recs is None else recs
    validate_economics(recs)
    lines = ["# Invented businesses (generic period trades): total, groups, then per group its record count and file id, then",
             "# per record: name; profit group, city capacity, minimum, maximum, number present; running cost group, land",
             "# value min and max, set-up time, float, protection; contents, populace, produce, kind, size, clothes, inherent",
             "# costs, stock value, inherent profit, building reference; set-up cost; union, police guard min and max, police",
             "# patrol min and max, fbi guard, capacity; five goods flags; police squads min and max; five phrases.",
             "# Generated by tools/make_data_pack.py; structural fields also live in the scenario."]
    lines += [str(len(recs)), "8"]
    pos = 0
    for g, n in enumerate(ECON_GROUPS):
        lines.append(f"{n} {g}")
        for r in recs[pos:pos + n]:
            lines += [r["name"],
                      f"{r['pg']} {r['cc']} {r['ccmin']} {r['ccmax']} 0",
                      f"{r['rcg']} {r['lvmin']} {r['lvmax']} {r['time']} {r['float']} {r['prot']}",
                      f"0 0 0 0 {r['size']} 0 {r['ic']} {r['sv']} {r['ip']} {r['bref']}",
                      str(r["setup"]),
                      " ".join(map(str, (0, *r["police"][:4], 0, r["storage"]))),
                      " ".join(map(str, r["goods"])),
                      " ".join(map(str, r["police"][4:]))]
            lines += _phrases(r["name"])
        pos += n
    return "\n".join(lines) + "\n"


def _income_mid(rec, band):
    """A middling weekly income of record `rec` at land band `band`: its inherent profit (the engine's income also
    has a term from the income table, small beside it, which this does not count)."""
    return rec["ip"]


def running_costs_table(knobs=None):
    """16 rows (land value bands) by RUNNING_COLUMNS columns: the cost fraction of the middling income of the
    commercial records of each building reference, rising with the band."""
    k = economy_knobs(knobs)
    recs = [r for r in economics_table(knobs) if r["group"] == 0 and r["ip"] > 0]
    rows = []
    for band in range(16):
        row = []
        for col in range(RUNNING_COLUMNS):
            mine = [_income_mid(r, band) for r in recs if r["bref"] == col]
            mean = sum(mine) / len(mine) if mine else 0
            row.append(round(k["cost_fraction"] / 100 * mean * (1 + band / 15)))
        rows.append(row)
    return rows


def validate_cost_table(rows, columns, what):
    if len(rows) != 16 or any(len(r) != columns for r in rows):
        raise ValueError(f"{what} must be 16 rows of {columns} cells")
    for i, row in enumerate(rows):
        for j, v in enumerate(row):
            if not 0 <= v <= 32767:
                raise ValueError(f"{what} row {i} column {j} is {v}, expected 0 to 32767")


def running_costs_text(rows=None, knobs=None):
    rows = running_costs_table(knobs) if rows is None else rows
    validate_cost_table(rows, len(rows[0]), "running costs")
    head = ["# Invented running costs: column count, then 16 rows (land value // 16), one cell per building reference.",
            "# The cost fraction of a middling income, rising with the land value. Generated by tools/make_data_pack.py;",
            "# not original data.", str(len(rows[0]))]
    return "\n".join(head + [" ".join(map(str, r)) for r in rows]) + "\n"


def empty_land_cost_table(knobs=None):
    """16 rows by one column: the land multiple of the cheapest set-up cost of the commercial records whose land value
    window covers the band's middle, starting at a ninth of the land multiple and rising with each band."""
    k = economy_knobs(knobs)
    recs = [r for r in economics_table(knobs) if r["group"] == 0]
    rows = []
    for band in range(16):
        mid = band * 16 + 8
        cheapest = min((r["setup"] for r in recs if r["lvmin"] <= mid <= r["lvmax"]), default=min(r["setup"] for r in recs))
        rows.append([k["land_multiple"] * cheapest * (band + 1) // 9])
    return rows


def empty_land_cost_text(rows=None, knobs=None):
    rows = empty_land_cost_table(knobs) if rows is None else rows
    validate_cost_table(rows, 1, "empty_land_cost")
    head = ["# Invented empty land cost: one column, 16 rows (land value // 16): a multiple of the cheapest set-up cost",
            "# of a commercial record that can be built at that land value. Generated by tools/make_data_pack.py; not",
            "# original data.", "1"]
    return "\n".join(head + [str(r[0]) for r in rows]) + "\n"


# ---- LAST_WEEK_REPORT, REPORT_MESSAGES, DEFAULT_HST (stage 5 step 9, docs/status/stage5-step9.md) -----------------------
# Wording and structure only; every text is our own. What the code reads of them (crates/formats/src/tables/text.rs):
# the report card shows line i of the report as it stands, except that lines 5, 6, 7 and 11 take a person's name in a
# single `%s`; the message log prints six lines of the report messages by index (below) as they stand; the default
# ranking is eleven entries of names, five numbers and a face.
REPORT_LINES = ["The job failed", "The job was done", "The job was cut short", "The job was called off",
                "Part of the job was done", "%s was killed on the job", "%s was arrested", "%s was wounded",
                "The target was missed", "The target was reached", "The target was lost", "%s died of wounds",
                "We lost some hoods"]
REPORT_NAME_LINES = (5, 6, 7, 11)
REPORT_MAX = 40
MESSAGE_LINES_COUNT = 70
MESSAGE_MIN, MESSAGE_MAX, MESSAGE_MAX_LINES = 65, 60, 128
MESSAGE_USED = {6: "The police are raiding the place!", 8: "The FBI have raided the place!", 10: "The police have taken me in!",
                35: "Someone is attacking me here!", 55: "I've been snatched off the street!", 64: "There's a fight going on here!"}
HST_ENTRIES = 11
HST_MAX_NAME = 13


def _plain_text(what, s, limit):
    if not (1 <= len(s) <= limit and all(0x20 <= ord(c) < 0x7F for c in s) and s[0] not in " #" and not s.endswith(" ")):
        raise ValueError(f"{what} is not 1 to {limit} printable ASCII characters")


def validate_report_lines(lines):
    if len(lines) != 13:
        raise ValueError(f"last week report has {len(lines)} lines, expected 13")
    for i, l in enumerate(lines):
        _plain_text(f"last week report line {i}", l, REPORT_MAX)
        want = 1 if i in REPORT_NAME_LINES else 0
        if l.count("%") != want or l.count("%s") != want:
            raise ValueError(f"last week report line {i} must have {want} `%s` and no other `%`")


def last_week_report_text(lines=None):
    lines = list(REPORT_LINES) if lines is None else lines
    validate_report_lines(lines)
    head = ["# Invented last week report lines (13). Lines 5, 6, 7 and 11 take a name in `%s`. Generated by",
            "# tools/make_data_pack.py; our own wording, not original data."]
    return "\n".join(head + lines) + "\n"


def report_messages_table():
    return [MESSAGE_USED.get(i, f"Radio note {i}") for i in range(MESSAGE_LINES_COUNT)]


def validate_report_messages(lines):
    if not MESSAGE_MIN <= len(lines) <= MESSAGE_MAX_LINES:
        raise ValueError(f"report messages has {len(lines)} lines, expected {MESSAGE_MIN} to {MESSAGE_MAX_LINES}")
    for i, l in enumerate(lines):
        _plain_text(f"report message line {i}", l, MESSAGE_MAX)
        if "%" in l:
            raise ValueError(f"report message line {i} has a `%`")


def report_messages_text(lines=None):
    lines = report_messages_table() if lines is None else lines
    validate_report_messages(lines)
    head = ["# Invented report messages: the message log shows lines 6, 8, 10, 35, 55 and 64 of this list as they stand;",
            "# the others are numbered notes. Generated by tools/make_data_pack.py; our own wording, not original data."]
    return "\n".join(head + lines) + "\n"


def default_ranking_table():
    """11 entries, names from the names-v1 rule, scores falling: [first, second, nick, score, territory, manpower,
    money, kills, gender, name group, head, hair, eyes, nose, mouth]."""
    heads = heads_table()
    out = []
    for i in range(HST_ENTRIES):
        gender, group = i % 2, i % NAME_GROUPS
        out.append([name_entry(group, gender, i), name_entry(group, 2, i + 5),
                    f"{ADJECTIVES[i % 16]} {NOUNS[(5 * i) % 16]}", 100000 - 7500 * i, 140 - 10 * i, 60 - 4 * i,
                    90000 - 6000 * i, 30 - 2 * i, gender, group, *_preset_portrait(heads, i)])
    return out


HST_HIGH = (1, 14, 63, 3, 7, 1, 7)


def validate_default_ranking(rows):
    if not 1 <= len(rows) <= HST_ENTRIES:
        raise ValueError(f"default ranking has {len(rows)} entries, expected 1 to {HST_ENTRIES}")
    for i, r in enumerate(rows):
        for what, n in zip(("given-name field", "family-name field", "alias field"), r[:3]):
            if not (1 <= len(n) <= HST_MAX_NAME and n[0].isascii() and n[0].isalpha() and not n.endswith(" ")
                    and all((c.isascii() and c.isalpha()) or c in " '-" for c in n)):
                raise ValueError(f"default ranking entry {i}: the {what} is not a name of 1 to {HST_MAX_NAME} letters")
        for what, v in zip(("score", "land_blocks", "men_count", "money", "kills"), r[3:8]):
            if not 0 <= v <= 2_000_000_000:
                raise ValueError(f"default ranking entry {i}: {what} is {v}, expected 0 to 2000000000")
        for what, v, hi in zip(("gender", "name group", "head", "hair", "eyes", "nose", "mouth"), r[8:15], HST_HIGH):
            if not 0 <= v <= hi:
                raise ValueError(f"default ranking entry {i}: {what} is {v}, expected 0 to {hi}")
        if i and r[3] > rows[i - 1][3]:
            raise ValueError(f"default ranking entry {i}: the score {r[3]} is above the entry before it")


def default_hst_text(rows=None):
    rows = default_ranking_table() if rows is None else rows
    validate_default_ranking(rows)
    head = ["# Invented default ranking: entry count, then per entry first name, second name, nickname, score, territory,",
            "# manpower, money, kills, gender, name group, head, hair, eyes, nose, mouth. Generated by",
            "# tools/make_data_pack.py from the names rule; not original data.", str(len(rows))]
    lines = []
    for i, r in enumerate(rows):
        lines += [f"# entry {i}"] + r[:3] + [" ".join(map(str, r[3:]))]
    return "\n".join(head + lines) + "\n"


# ---- ACTIONS (stage 5 step 10, docs/status/stage5-step10.md) ------------------------------------------------------------
ACTIONS_ROWS = 13  # body sets: the engine indexes one row per carry state
ACTIONS_COLS = 51  # actions
ACTIONS_MAX_ANIM = 255


def actions_table():
    """Rule actions-v1: every body set's action `c` plays animation `c`. The generated actor description
    (`procedural-v2` in actors.json) numbers the people animations the same way, so the table is the identity and
    needs no per-weapon art."""
    return [[c for c in range(ACTIONS_COLS)] for _ in range(ACTIONS_ROWS)]


def validate_actions(rows):
    if len(rows) != ACTIONS_ROWS:
        raise ValueError(f"actions table has {len(rows)} rows, expected {ACTIONS_ROWS}")
    for r, row in enumerate(rows):
        if len(row) != ACTIONS_COLS:
            raise ValueError(f"actions row {r} has {len(row)} columns, expected {ACTIONS_COLS}")
        for c, v in enumerate(row):
            if not (0 if c < 3 else -1) <= v <= ACTIONS_MAX_ANIM:
                raise ValueError(f"actions row {r} column {c} is {v}")


def actions_text(rows=None):
    rows = actions_table() if rows is None else rows
    validate_actions(rows)
    head = ["# Invented action table: 13 rows (body sets) of 51 animation numbers (action columns), -1 = none.",
            "# Generated by tools/make_data_pack.py, rule actions-v1; not original data."]
    return "\n".join(head + [" ".join(map(str, row)) for row in rows]) + "\n"


# ---- HEADS, LOCATIONS, DAMAGE_DAT (stage 5 step 10, docs/status/stage5-step10.md) --------------------------------------
PROVENANCE_WORLD = "Generated by tools/make_data_pack.py (rules heads-v1, locations-v1, damage-v1); written for this project, not original data."


def _portrait_layout():
    """The generated portrait art's casting and wardrobe (tools/blender/portraits/layout.py, plain Python)."""
    import importlib.util
    path = pathlib.Path(__file__).with_name("blender") / "portraits" / "layout.py"
    spec = importlib.util.spec_from_file_location("portrait_layout", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


HEADS_FACE_PARTS = [17, 0, 11, 5, 1, 13]  # photo ground, head, nose, eyes, hair, mouth: first sprite of each in a face bank
HEADS_FACE_KINDS = [1, 1, 2, 6, 4, 4]  # variants of each: the generated face bank is head 0, hair 1-4, eyes 5-10, nose 11-12, mouth 13-16, ground 17
HEADS_STYLES = 8  # walking-sprite sets (the generated actor description has 8 look groups)
HEADS_MALE_FACES = 33  # faces 0..32 are men, 33..59 women; 60 and 61 are in the bank but in no list (unused)
HEADS_GROUPS = NAME_GROUPS  # name groups: 15
HEADS_SLOT_KIND = ("formal", "formal", "formal", "formal", "uniform", "casual", "casual", "casual", "clergy", "formal", "press")
# What each set of clothes shows is in tools/blender/portraits/layout.py. Set 20 is empty: its two men are painted dressed.
HEADS_SETS = {"men": {"formal": [0, 12], "casual": [4, 6, 13, 14, 15], "clergy": [7, 8, 9, 10, 11], "press": [3]},
              "women": {"formal": [1, 16, 17, 18], "casual": [5, 19], "clergy": [1, 16, 17, 18], "press": [1, 16, 17, 18]}}
HEADS_UNIFORM = [2]


def heads_table():
    lay = _portrait_layout()
    clothes = []
    for n in sorted(lay.COSTUMES):
        runs = [r for r in lay.COSTUMES[n] if r]
        half = sum(c for _, c in runs)
        clothes.append({"layers": [
            {"sprites": [list(range(s, s + c)) for s, c in runs], "files": [[n] * c for _, c in runs]},
            {"sprites": [list(range(s - half, s - half + c)) for s, c in runs], "files": [[n] * c for _, c in runs]}]})
    outfit_groups = []
    for sex in ("men", "women"):
        outfit_groups.append([HEADS_UNIFORM if kind == "uniform" else HEADS_SETS[sex][kind] for kind in HEADS_SLOT_KIND])
    faces = [{"file": f"face-{i}.spr", "group": 1 if lay.female(i) else 0, "sprites": HEADS_FACE_PARTS,
              "kinds": HEADS_FACE_KINDS, "style": i % HEADS_STYLES} for i in range(lay.FACES)]
    men = [i for i in range(HEADS_MALE_FACES)]
    women = [i for i in range(HEADS_MALE_FACES, 60)]
    parts = []
    for g in range(HEADS_GROUPS):
        k = g % 14  # group 14 repeats group 0 (every face stays in one of the first 14 groups)
        parts.append([[m for m in men if m % 14 == k], [w for w in women if (w - HEADS_MALE_FACES) % 14 == k]])
    return {"provenance": PROVENANCE_WORLD, "clothes_files": [f"outfit-{n}.spr" for n in sorted(lay.COSTUMES)],
            "clothes": clothes, "outfit_groups": outfit_groups, "parts": parts, "faces": faces}


def validate_heads(h):
    nf = len(h["faces"])
    if not 1 <= nf <= 64:
        raise ValueError(f"heads: {nf} faces")
    if len(h["clothes"]) != len(h["clothes_files"]):
        raise ValueError("heads: clothes and clothes_files differ in length")
    for g, group in enumerate(h["outfit_groups"]):
        if len(group) < 11 or any(not lst or any(c >= len(h["clothes"]) for c in lst) for lst in group):
            raise ValueError(f"heads: outfit group {g} has an empty slot or a missing clothes set")
    for i, f in enumerate(h["faces"]):
        if f["group"] >= len(h["outfit_groups"]) or len(f["sprites"]) != 6 or len(f["kinds"]) != 6:
            raise ValueError(f"heads: face {i} is malformed")
        for k, hi in zip(f["kinds"][2:], (2, 6, 4, 4)):
            if not 1 <= k <= hi:
                raise ValueError(f"heads: face {i} variant count {k}")
    if len(h["parts"]) < 15:
        raise ValueError("heads: fewer than 15 name groups")
    for g, (men, women) in enumerate(h["parts"]):
        if not men or not women or any(f >= nf for f in men + women):
            raise ValueError(f"heads: name group {g} has an empty list or a missing face")


def heads_text(h=None):
    import json
    h = heads_table() if h is None else h
    validate_heads(h)
    return json.dumps(h, separators=(",", ":")) + "\n"


LOC_COUNT = 551  # saved maps name locations by number; the largest scenario number is 550
LOC_TABLE = [0, 95, 95, 95, 245, 245, 245, 246, 249, 263, 267, 270, 306, 307]
LOC_RECORDS = 308
LOC_SEQ_CATEGORIES = (3, 7, 8, 9, 11)  # categories whose records have storeys to choose; the rest are one ground piece
LOC_NO_DOOR_CATEGORY = 11
LOC_SEQUENCES = 3
LOC_ROWS, LOC_COLS = 6, 5
LOC_PIECE_KINDS = 6  # the generated piece bank: kind of piece n is n % 6 (0 road, 1 paving, 2 grass, 3 water, 4 masonry, 5 roof)
LOC_PIECE_SPAN = 400


def _location_role(i):
    """What location `i` is for, by the layout of locations_table: ground records, sequence pieces, colours, specials, rubble."""
    if i < LOC_RECORDS:
        return "ground"
    j = i - LOC_RECORDS
    if j < LOC_SEQUENCES * 6:
        return ("mid", "mid", "extra", "top", "top", "top")[j % 6]
    return "other"


def _location_piece(i):
    role = _location_role(i)
    n = LOC_PIECE_KINDS * (i % LOC_PIECE_SPAN)
    return n + {"ground": (0, 1, 2)[i % 3], "mid": 4, "extra": 4, "top": 5, "other": 3}[role]


def locations_table():
    categories = []
    for r in range(LOC_RECORDS):
        c = 0
        for k, start in enumerate(LOC_TABLE):
            if start <= r and (k + 1 == len(LOC_TABLE) or r < LOC_TABLE[k + 1]):
                c = k
        categories.append(c)
    locations = []
    for i in range(LOC_COUNT):
        cells = [[_location_piece(i)] * (LOC_COLS - (1 if r % 2 == 0 else 0)) for r in range(LOC_ROWS)]
        grid = {"rows": LOC_ROWS, "cols": LOC_COLS, "cells": cells}
        locations.append({"grids": [grid] * 4, "flag": i % 8})
    records = []
    for r in range(LOC_RECORDS):
        cat = categories[r]
        seqs = []
        if cat in LOC_SEQ_CATEGORIES:
            seqs = [r % LOC_SEQUENCES] + ([(r + 1) % LOC_SEQUENCES] if cat == 3 and r % 4 == 0 else [])
        door = 0xFFFFFFFF if cat == LOC_NO_DOOR_CATEGORY else 0x30303030
        records.append({"bytes": seqs, "a": r, "b": door, "c": 65535, "d": 65535, "e": 255})
    first = LOC_RECORDS
    sequences = []
    for k in range(LOC_SEQUENCES):
        base = first + 6 * k
        sequences.append([[base, base + 1], [base + 2] if k % 2 else [], [base + 3, base + 4, base + 5]])
    other = first + 6 * LOC_SEQUENCES
    colours0 = list(range(other, other + 4))
    colours1 = list(range(other + 4, other + 8))
    overlays = [other + 8, other + 9]
    words = [other + 10, other + 11, other + 12, other + 13]
    rubble = [[other + 14 + 16 * b + k for k in range(16)] for b in range(3)]
    blocks = [[[v for w in rubble[b] for v in (w & 255, w >> 8)]] for b in range(3)]
    return {"provenance": PROVENANCE_WORLD, "table": LOC_TABLE, "locations": locations, "records": records,
            "sequences": sequences, "blocks": blocks, "words": words, "lists": [colours0, colours1, overlays]}


def validate_locations(d):
    n = len(d["locations"])
    if not LOC_COUNT <= n <= 65535:
        raise ValueError(f"locations: {n} locations, saved maps need at least {LOC_COUNT}")
    t = d["table"]
    if len(t) != 14 or t[0] != 0 or any(a > b for a, b in zip(t, t[1:])) or t[-1] >= len(d["records"]):
        raise ValueError("locations: bad category table")
    for i, loc in enumerate(d["locations"]):
        for g in loc["grids"]:
            if len(g["cells"]) != g["rows"] or any(len(row) != g["cols"] - (1 if r % 2 == 0 else 0) for r, row in enumerate(g["cells"])):
                raise ValueError(f"locations: location {i} has a grid of the wrong shape")
    for i, r in enumerate(d["records"]):
        if r["a"] >= n or any(s >= len(d["sequences"]) for s in r["bytes"]):
            raise ValueError(f"locations: record {i} names a location or sequence that does not exist")
    for i, s in enumerate(d["sequences"]):
        if not s[0] or not s[2] or any(v >= n for lst in s for v in lst):
            raise ValueError(f"locations: sequence {i} is malformed")
    for lst in d["blocks"]:
        for rec in lst:
            if len(rec) != 32 or any(rec[2 * k] + 256 * rec[2 * k + 1] >= n for k in range(16)):
                raise ValueError("locations: a rubble record is malformed")
    if any(w >= n for w in d["words"]) or len(d["lists"][0]) < 2 or len(d["lists"][1]) < 2 or not d["lists"][2]:
        raise ValueError("locations: special or colour lists are malformed")


def pavement_shape(i):
    """Paving facing into the block: straight edges, corners and inside returns.
    Numbers here select the project's overhead_layout.QUADS, not a game table.
    """
    if i < 0x10:
        return i % 8
    if i < 0x14:
        return 14 + i - 0x10
    if 0x15 <= i <= 0x20:
        return (2, 3, 0, 1, 7, 4, 6, 5, 4, 5, 7, 6)[i - 0x15]
    if 0x21 <= i <= 0x24:
        return i % 4
    if i in (0x14, 0x28, 0x29):
        return 18  # full-width walking surface, including open lots
    return None


def walking_quarters():
    """0x606450 indexes by street kind (not the cosmetic lane look), x half then y half."""
    from blender.buildings.overhead_layout import QUADS

    # 0x711AE0 normalises the apron looks to straight street kinds before
    # lookup. Keep 0x28 (both road and rail flags) clear for traffic.
    def surface(i):
        return None if 0x21 <= i <= 0x24 or i == 0x28 else pavement_shape(i)

    return bytes(q in QUADS.get(surface(i), "").split()
                 for i in range(94) for q in ("tl", "bl", "tr", "br"))


def waterfront(i, flip):
    """Screen edge of the land, looking along the two projected city axes."""
    if 0x44 <= i <= 0x47:
        return "quay_" + ("sw", "ne", "nw", "se")[(i - 0x44) ^ int(flip)]
    if 0x48 <= i <= 0x4F:
        # A projecting point has land diagonally across the corner.
        # A recessed inlet has land on both adjoining sides.
        return ("point_" if i < 0x4C else "inlet_") + "senw"[(i % 4) ^ (2 if flip else 0)]
    if 0x50 <= i <= 0x53:
        return ("end_nw", "end_ne", "quay_sw", "quay_se")[(i - 0x50) ^ (3 if flip else 0)]
    if i in (0x55, 0x56):
        return "span_" + ("ne", "sw")[(i - 0x55) ^ int(flip)]
    if 0x57 <= i <= 0x5A:
        return "pier_" + "nwes"[(i - 0x57) ^ (3 if flip else 0)]
    return "water"


def rendered_locations():
    """Keep the generated record and save IDs but dress them with our rendered modules."""
    from blender.buildings import layout

    d = locations_table()
    d["provenance"] = PROVENANCE_WORLD.replace("locations-v1", "locations-v2")
    # A render can supply multiple sets of IDs. Take the first picture at
    # each coordinate. The street renderer stacks each column separately;
    # the odd ones start half a cell higher and have an extra bottom cell.
    def module(name):
        return {(x, y): p for p, x, y in reversed(layout.MODULES[name])}

    def grid(pieces, height=LOC_COLS):
        return {"rows": LOC_ROWS, "cols": height,
                "cells": [[pieces.get((x, y), 0) for y in range(height - 1 + x % 2)]
                          for x in range(LOC_ROWS)]}

    # new_city::TileLayer: the railway station uses civic 10 between two
    # category-11 ends. Each render includes the deck and all its supports.
    # The holes around the piers share cells with the pavement below.
    def complete(name, shared=None):
        height = layout.height(name) // 32
        pieces = {}
        if shared:
            shift = height - layout.height(shared) // 32
            pieces = {(x, y + shift): p for (x, y), p in module(shared).items()}
        return grid(pieces | module(name), height)

    platform = complete("station", "pavement")
    hall = complete("station_hall", "pavement")
    steps = complete("station_steps", "pavement")
    whole = {LOC_TABLE[8] + 10: [platform, platform],
             LOC_TABLE[11] + 12: [hall, steps],
             LOC_TABLE[11] + 13: [steps, hall]}
    # The cemetery has two nave tiles and one tower. Its spire replaces
    # only the middle of the gable, six rows above the ordinary nave.
    whole[LOC_TABLE[7] + 1] = [complete("steeple", "nave")] * 2
    whole[LOC_TABLE[11] + 1] = [complete("nave")] * 2
    # These parts are single-level records too. In particular, a whole
    # side of an industrial block can consist of three halls.
    whole[LOC_TABLE[6]] = [complete("hall")] * 2
    whole[LOC_TABLE[13]] = [grid({(x, y): p for p, x, y in layout.MODULES["lantern"]
                                  if 2090 <= p <= 2119}, layout.height("lantern") // 32)] * 2
    # The municipal centre and four arms have porticos. Each corner
    # shares the six missing cells with the portico render.
    for civic, part in ((0, 10), (1, 16), (2, 31), (3, 15), (5, 14),
                        (6, 32), (7, 11), (9, 33), (11, 8), (12, 34)):
        whole[LOC_TABLE[8] + civic] = [complete("civic")] * 2
        whole[LOC_TABLE[11] + part] = [complete("corner", "civic")] * 2

    # Small lots have a single saved level. The two-storey house borrows
    # four cells from the separate floors, then the terrace changes its front.
    def two_storeys(name, base, upper):
        pieces = module(name)
        for floor, shift in ((base, 5), (upper, 3)):
            for (x, y), p in module(floor).items():
                pieces.setdefault((x, y + shift), p)
        return pieces

    house = two_storeys("rowhouse", "flats", "balcony")
    works = two_storeys("works", "depot", "mill")
    for n, pieces in enumerate((works, house, house | module("terrace"))):
        whole[LOC_TABLE[10] + n] = [grid(pieces, layout.height("rowhouse") // 32)] * 2

    # Fill missing road cells with the road half of the opposite kerb.
    road = {}
    kerbs = {side: module("kerb_" + side) for side in "nswe"}
    for x, y in module("pavement"):
        # Choose the strip whose paved edge is furthest from the cell.
        u, v = layout.surfaces.ground(x * 32 + 16, y * 32 + 16 * (1 - x % 2))
        distance = {"s": u, "n": 96 - u, "w": v, "e": 96 - v}
        side = max((s for s in kerbs if (x, y) in kerbs[s]), key=distance.get)
        road[x, y] = kerbs[side][x, y]
    for name in layout.MODULES:
        if name.split("-")[0] == "asphalt":
            road.update(module(name))

    def street(i, flip):
        # Map axes project up-right and down-right. Face paving into
        # the block; turning the camera swaps both axes.
        shape = pavement_shape(i)
        if shape is not None and shape != 18:
            edge = shape if shape < 8 else shape - 10
            side = ("s", "n", "w", "e", "s", "e", "n", "w")[edge]
            if flip:
                side = {"w": "e", "e": "w", "s": "n", "n": "s"}[side]
            prefix = "kerb_" if edge < 4 else "bend_" if shape < 8 else "inside_"
            return road | module(prefix + side)
        # In the rendered bank rail_v runs up-right (tram rows) and
        # rail_u down-right (columns). Turning the view keeps each axis.
        if 0x25 <= i <= 0x27:
            return module(("rail_v", "rail_u", "crossing")[i - 0x25])
        # new_city::finish can dress an avenue lane with any of five worn looks.
        if i == 0x36 or 0x30 <= i <= 0x34:
            return road
        if i == 0x29 or 0x37 <= i <= 0x43:
            return module("lawn")
        return module("pavement")

    for i, loc in enumerate(d["locations"]):
        if 0x38 <= i <= 0x43:
            # lot_fences reserves gaps for the entrances. The first
            # pair lays turf, the second adds the raised ironwork.
            # The corners of a recessed return point the same way.
            sides = ("nw", "ne", "se", "sw") if i < 0x3c else ("w", "n", "e", "s")
            loc["grids"] = [grid(module("lawn"))] * 2 + [
                grid(module("fence_" + sides[(i % 4 + turn) % 4])) for turn in (0, 2)]
            continue
        if 0x44 <= i <= 0x5A:
            views = []
            for flip in (False, True):
                name = waterfront(i, flip)
                height = layout.height(name) // 32
                bed = module("water")
                # Towers are sparse. Continue the masonry and parapet
                # through their gaps, with the tower itself on top.
                if name.startswith("pier_"):
                    corner = name[-1]
                    bed.update(module("span_ne" if corner in "ne" else "span_sw"))
                    # The quay continues under the landing. A span cell
                    # includes water below its girder and would cut a hole
                    # in the near wall where both strips claim the cell.
                    bed.update(module("quay_nw" if corner in "nw" else "quay_se"))
                elif name.startswith("end_"):
                    bed.update(module("quay_" + name[-2:]))
                base = {(x, y + height - LOC_COLS): p for (x, y), p in bed.items()}
                views.append(grid(base | module(name), height))
            loc["grids"] = views * 2
            continue
        if i < LOC_TABLE[1]:
            loc["grids"] = [grid(street(i, flip)) for flip in (False, True)] * 2
            continue
        if i in whole:
            loc["grids"] = whole[i] * 2
            loc["whole_building"] = True
            continue
        if i < LOC_RECORDS:
            if d["records"][i]["bytes"]:
                name = ("shop", "flats", "bank")[i % 3]
            else:
                name = "pavement"
        elif i < LOC_RECORDS + LOC_SEQUENCES * 6:
            seq, slot = divmod(i - LOC_RECORDS, 6)
            name = (("storey", "balcony", "office")[seq] if slot < 2 else
                    "attic" if slot == 2 else ("roof", "mansard", "pitched")[slot - 3])
        elif i in d["lists"][2]:
            name = "viaduct"
        elif i in d["words"][:3]:
            # No projecting trim over the rendered walls.
            loc["grids"] = [grid({})] * 4
            continue
        elif i in d["lists"][0]:
            # The street camera replaces the top visible floor. Slot zero
            # is reserved for damage, while intact lots draw slots 1..3.
            name = ("cutaway", "cutaway_boards", "cutaway_rooms", "cutaway")[d["lists"][0].index(i)]
        elif i in d["lists"][1]:
            name = ("cutbase", "cutbase_boiler", "cutbase", "cutbase_cellar")[d["lists"][1].index(i)]
        else:
            name = "pavement"
        loc["grids"] = [grid(module(name), layout.height(name) // 32)] * 4
    return d


def fit_rooftops(d):
    """Rooftop View draws the last location's flag, not its street grid (0x756FE0).
    Match the pack's street roles and building sequences to citymap.py's artwork.
    """
    from blender.buildings import overhead_layout as art

    # Paved quarters face the inside of each block (new_city::pavement_ring).
    # The two avenue directions have different corner and tram-line looks.
    ground = {i: shape for i in range(LOC_TABLE[1]) if (shape := pavement_shape(i)) is not None}
    # The first left/top pieces bake in a wall shadow. A whole row of
    # those across an open avenue apron draws a second, false kerb.
    # The alternate pieces have the same paving without a wall.
    ground = {i: {0: 8, 2: 10}.get(shape, shape) for i, shape in ground.items()}
    ground.update({0x25: 20, 0x26: 21, 0x27: 22, 0x36: 19})
    # new_city::finish can replace an avenue lane's plain road with a worn road.
    ground.update({i: 24 for i in range(0x30, 0x35)})
    # lot_fences (0x554D50 / 0x554070) starts at the north edge, then
    # runs clockwise. The open centre stays turf beside the small houses.
    plain = art.LAWNS[-1]
    ground.update({0x29: plain, 0x37: plain})
    ground.update(dict(zip(range(0x38, 0x44), art.LAWNS[:-1], strict=True)))
    ground.update(zip(range(LOC_TABLE[10], LOC_TABLE[11]), (59, 62, 74)))
    # Straight quays, turns, open water and the two sides of the bridge.
    ground.update(zip(range(0x44, 0x50), art.WATER))
    # The two diagonal bends with extra end pieces (TileLayer::apply)
    # continue a straight bank up to the inside corner. Only 0x54 is open.
    ground.update({0x50: 39, 0x51: 38, 0x52: 37, 0x53: 40, 0x54: 49})
    ground.update(zip(range(0x55, 0x5B), range(50, 56)))

    locs = d["locations"]
    for i, loc in enumerate(locs):
        loc["flag"] = ground.get(i, 18)  # full pavement
    for i, record in enumerate(d["records"]):
        if record["bytes"]:
            locs[i]["flag"] = (59, 62, 74)[i % 3]
    for seq, (middle, extra, tops) in enumerate(d["sequences"]):
        # A storey can be exposed as well as a finished roof.
        flat, mansard, pitched = ((59, 73, 57), (60, 74, 62), (70, 75, 79))[seq]
        for i in middle + extra:
            locs[i]["flag"] = flat
        for i, roof in zip(tops, (flat, mansard, pitched)):
            locs[i]["flag"] = roof
    for i in d["lists"][2]:
        locs[i]["flag"] = 88  # open rail deck
    d["provenance"] += " Roofs: rendered overhead bank."


def locations_text(d=None):
    import json
    d = locations_table() if d is None else d
    validate_locations(d)
    return json.dumps(d, separators=(",", ":")) + "\n"


DAMAGE_BANK_FRAMES = [16]  # the generated Damage.dat overlay bank (tools/blender/buildings/damage_convert.py): one bank of 16 frames
DAMAGE_BURN_STEPS = 16
DAMAGE_RUIN_STEPS = 12


def marker_damage_table():
    burn = [{"banks": [0], "dx": [16 + 6 * (i % 4)], "dy": [64 + 4 * (i % 3)], "refresh": False} for i in range(DAMAGE_BURN_STEPS)]
    ruin = [{"banks": [0, 0], "dx": [8 + 4 * (i % 3), 40 - 4 * (i % 3)], "dy": [72, 60 + 4 * (i % 2)], "refresh": i == 0}
            for i in range(DAMAGE_RUIN_STEPS)]
    return {"provenance": PROVENANCE_WORLD, "scripts": [burn, ruin], "bank_frames": DAMAGE_BANK_FRAMES}


def validate_marker_damage(d):
    if len(d["scripts"]) != 2 or not d["bank_frames"] or any(not 1 <= f <= 255 for f in d["bank_frames"]):
        raise ValueError("damage: needs 2 scripts and 1 to 255 banks of 1 to 255 frames")
    for s, script in enumerate(d["scripts"]):
        if not 1 <= len(script) <= 255:
            raise ValueError(f"damage: script {s} has {len(script)} steps")
        for i, st in enumerate(script):
            k = len(st["banks"])
            if k > 8 or len(st["dx"]) != k or len(st["dy"]) != k or any(b >= len(d["bank_frames"]) for b in st["banks"]) \
                    or any(o >= 256 for o in st["dx"] + st["dy"]):
                raise ValueError(f"damage: script {s} step {i} is malformed")


def marker_damage_text(d=None):
    import json
    d = marker_damage_table() if d is None else d
    validate_marker_damage(d)
    return json.dumps(d, separators=(",", ":")) + "\n"


# ---- SCENARIO, SCENARIO_MULTIPLAYER, TUTORIAL (stage 5 step 11, docs/status/stage5-step11.md) ---------------------------
MENU_MAX_ENTRIES = 32
MENU_MAX_TITLE = 40
MENU_MAX_LINE = 60
MENU_MAX_LINES = 8


class CityStart(NamedTuple):
    title: str
    file: str
    lines: list[str]
    seed: int = 0
    economy: int = 1
    opponents: int = 1
    money: int = 6000
    hoods: int = 6
    businesses: int = 1


# Ordinary Python-only builds reuse the last successful screen. The release
# generator tests those seeds first, then tries successive ones where needed.
SEED_FILE = pathlib.Path(__file__).with_name("independent_seeds.json")
SEEDS = json.loads(SEED_FILE.read_text(encoding="ascii"))
CITY_STARTS = [
    CityStart("Dockside Dues", "Harbour.dat",
              ["[A busy harbour and three patient rivals give",
               "your new crew time to find customers. Collect",
               "what is owed and outlast the other gangs.]"], opponents=0),
    CityStart("Last Train to Cinder", "Cinder.dat",
              ["[No river, bridges or docks. Follow the rails to",
               "find trade for your two businesses. The other",
               "crews are quiet, but money is tight.]"],
              economy=0, opponents=0, money=3400, hoods=7, businesses=2),
    CityStart("The Gilt Mile", "Gilt.dat",
              ["[Ten businesses and a full till put you on",
               "the right side of a boom. Your rivals have",
               "just as much money and a taste for trouble.]"],
              economy=2, opponents=2, money=9700, hoods=9, businesses=10),
    CityStart("Ten at the Table", "Table.dat",
              ["[Ten mouths to feed on the takings of a single",
               "business. Put the crew to work before payday",
               "and find out which neighbours you can trust.]"],
              opponents=3, money=5200, hoods=10),
    CityStart("Stillwater Bend", "Bend.dat",
              ["[No trains here. Work the streets on your bank",
               "of the river, then send a team across a bridge",
               "to see who runs the other side.]"]),
    CityStart("Long Acre", "Acre.dat",
              ["[Five businesses give you a foothold in this",
               "city. Trade is brisk and the rivals are patient.",
               "How far can you stretch your eight hoods?]"],
              economy=2, opponents=0, money=8600, hoods=8, businesses=5),
    CityStart("Ashbelt", "Ashbelt.dat",
              ["[Thin pickings. Three shops must pay",
               "for a crew of eight. Watch the books while",
               "aggressive rivals divide up the streets.]"],
              economy=0, opponents=2, money=4500, hoods=8, businesses=3),
]
CITY_STARTS = [s._replace(seed=SEEDS[s.file]) for s in CITY_STARTS]
# The table reader joins physical lines. Its ~ marker keeps the three
# lines separate on the scenario page and in Objectives.
SCENARIO_LIST = [(s.title, [line + "~" for line in s.lines[:-1]] + s.lines[-1:], s.file) for s in CITY_STARTS]
MULTIPLAYER_LIST = []  # multiplayer is not part of the independent pack (owner decision of stage 5)
TUTORIAL_LIST = []     # no tutorials yet: an empty page


def validate_menu_list(entries):
    if len(entries) > MENU_MAX_ENTRIES:
        raise ValueError(f"menu list has {len(entries)} entries, expected at most {MENU_MAX_ENTRIES}")
    seen_t, seen_f = set(), set()
    for i, (title, lines, file) in enumerate(entries):
        for what, text, hi in [(f"entry {i} title", title, MENU_MAX_TITLE)] + [(f"entry {i} line {k}", l, MENU_MAX_LINE) for k, l in enumerate(lines)]:
            if not 1 <= len(text) <= hi or not all(32 <= ord(c) < 127 for c in text) or text[0] in " #" or text.endswith(" "):
                raise ValueError(f"menu {what} {text!r} is not 1 to {hi} printable ASCII characters")
        if "[" in title or "]" in title:
            raise ValueError(f"menu entry {i} title has a bracket")
        if not 1 <= len(lines) <= MENU_MAX_LINES or not lines[0].startswith("[") or not lines[-1].endswith("]") \
                or lines[-1].count("]") != 1 or any("]" in l for l in lines[:-1]):
            raise ValueError(f"menu entry {i} description must be 1 to {MENU_MAX_LINES} lines, start with `[` and end with a single `]`")
        stem = file[:-4] if file.endswith(".dat") else ""
        if not 1 <= len(stem) <= 32 or not all(c.isascii() and (c.isalnum() or c in "-_") for c in stem):
            raise ValueError(f"menu entry {i} file {file!r} is not a name of 1 to 32 letters, digits, - or _ plus .dat")
        if title.lower() in seen_t or file.lower() in seen_f:
            raise ValueError(f"menu entry {i} repeats the title or file of an earlier entry")
        seen_t.add(title.lower())
        seen_f.add(file.lower())


def _menu_text(kind, entries):
    validate_menu_list(entries)
    out = [f"# Invented {kind} list: entry count, then per entry the title, the description lines (the first starts with [, the",
           "# last ends with ]) and the scenario file. Generated by tools/make_data_pack.py (rule menus-v1); not original data.",
           str(len(entries))]
    for title, lines, file in entries:
        out += [title] + lines + [file]
    return "\n".join(out) + "\n"


def scenario_text(entries=None):
    return _menu_text("scenario", SCENARIO_LIST if entries is None else entries)


def scenario_multiplayer_text(entries=None):
    return _menu_text("network starts", MULTIPLAYER_LIST if entries is None else entries)


def tutorial_text(entries=None):
    return _menu_text("guided starts", TUTORIAL_LIST if entries is None else entries)


def scenario_template(recipe=None):
    """Uncompressed scenario chunks (formats::save), ready for the city builder.
    Empty counted lists, optional pointers, bitmaps and tallies are zero. The
    builder replaces the blank map and uses the objects as class prototypes.
    """
    import struct

    if recipe is None:
        recipe = CITY_STARTS[0]

    def words(*values):
        return struct.pack(f"<{len(values)}I", *values)

    def entity(kind, size, prefix=0):
        # Facing, inverse facing, frame, sprite word and action precede kind.
        data = bytearray(size)
        data[prefix + 6] = kind
        if 0x10 <= kind <= 0x24:
            # Civilian_ctor (0x5D1D20), also the base of every squad leader.
            # The last 12 bytes of an empty 72-byte civilian are the flag
            # groups of flags64_to_saved. Without bit 19 the leader walks
            # but never ticks his followers and repeatedly waits for them.
            flags = prefix + 72 - 12
            # 0x5D8160: bits 2..6 are a signed sidestep distance, not
            # individual switches. At zero the detour ends where it starts
            # and two visible pedestrians can keep turning on the spot.
            sidestep = ((1 << 3) | (1 << 4)) >> 2
            data[flags + 2] = sidestep
            data[flags + 10] = 1
        if 0x1A <= kind <= 0x1F:
            # HoodBase_ctor (0x460209): no known territory. A zero here
            # would credit sightings to gang zero until a claim is found.
            data[prefix + 72 + 11] = 0xF
        return bytes(data)

    one = words(1)
    # Group slots 3 and 4 are reversed in memory. All monetary values and
    # mutable attributes come from the pack before construction. Size is a
    # structural field: Business::apply_numbers leaves it alone. The AI
    # filters for one-lot types using byte 4 of the saved b_3c array.
    businesses = bytearray(74 * sum(ECON_GROUPS))
    for i, rec in enumerate(economics_table()):
        start = 74 * i
        businesses[start + 7 + 4] = rec["size"]
        businesses[start + 18:start + 22] = bytes(rec["police"][:4])
        businesses[start + 7 + 16] = rec["storage"]
        # After b_3c, six integers and two arrays of four tallies.
        businesses[start + 65:start + 70] = bytes(rec["goods"])
        businesses[start + 70:start + 72] = bytes(rec["police"][4:])
    slots = [0, 1, 2, 4, 3, 5, 6, 7]
    economy = (words(sum(ECON_GROUPS), *(ECON_GROUPS[i] for i in slots),
                     *(sum(ECON_GROUPS[:i]) for i in slots)) + bytes(32)
               + businesses + bytes(5 + 3 + 1 + 5)
               + bytes(40 * 15) + words(PROFIT_ROWS, PROFIT_COLS)
               + b"".join(words(*row) for row in illegal_profit_table()))
    # Four active slots, week one, no clocks, civic sites, junctions or carts.
    width, height = 40, 32
    block = bytes(17 + 25 * 31)  # 25 class-zero tiles without paths
    # Chunk 2 holds the build seed, not the in-play generator state. The
    # blank prototype always has standard dimensions. Chunk 25 supplies
    # the game options; its spare last word selects the large builder.
    settings = words(0, 0, 0, 0, 0, recipe.economy | (recipe.opponents << 8),
                     recipe.money, recipe.hoods, recipe.businesses, 0)
    city = (words(1, recipe.seed, width, height, 0, 0) + bytes([1, 1]) + bytes(8)
            + bytes([1] * 4) + one + bytes(12 + 16 + 32 + 37 * 6 + 41 * 33 * 4)
            + block * (width * height) + words(0))
    pairs = (NAME_LIST * NAME_LIST + 7) // 8
    bitmap = words(NAME_LIST, NAME_LIST, pairs) + bytes(pairs)
    # Scenario-layout object sizes, including empty nested lists. A tag
    # precedes each resident and mixed hood, not the fixed-class lists.
    residents = words(2) + b"\x10" + entity(16, 72) + b"\x18" + entity(24, 94)
    mixed = words(2) + b"\x1a" + entity(26, 171) + b"\x1b" + entity(27, 117)
    # place_groups needs both prototypes or it skips every onlooker.
    # Group23 (0x6EF380): leader, grid, home, counted members, counter.
    group = entity(35, 72) + bytes(12 + 6) + one + entity(25, 72) + words(0)
    member_refs = 5 + 4 + 4  # actor, civilian, leader id (no presence flag)
    # Bird_ctor (0x6240C0) and its follower (0x624220) both use
    # class 6. The city builder clones the first available follower.
    flock = entity(6, 33) + one + entity(6, 25) + words(0)
    population = (residents + one + entity(36, 105) + one + flock
                  + one + group + one + entity(29, 110) + mixed
                  + words(0) + one + entity(15, 48) + one + entity(32, 85, 9))
    # Garage precedes each chief. Supply one agent and one patrol officer.
    federal = entity(34, 167, 9)
    police = entity(33, 227, 9)
    agencies = (one + federal[:-8] + one + entity(19, 83) + federal[-4:]
                + one + police[:-104] + one + entity(17, 81) + police[-100:])
    # Vehicle_set_axis (0x613680) expands each model's headings onto a
    # 256-step circle. Without the shift even a southbound turn heads north.
    def model(dirs, speeds, crates=0):
        shift = (256 // dirs).bit_length() - 1
        return bytes([dirs, 0, 0, crates, *speeds, 0, shift, 0, 0, 0])

    # Our cruise times per 96-unit tile: 32 ticks on side streets, 24 on
    # avenues. Streetcars keep a steady pace; trains keep their own speed.
    local = 96 // 32
    road = (local, 96 // 24)
    # Model 2 carries the four-person sweeps (0x576F50). Give patrols
    # time to scan side streets and clear the through lanes promptly.
    patrol = (96 // 48, 96 // 16)

    # Raid goods (0x4D25AE) stop at byte 3. Give cars a small boot and
    # the truck four times the load; transit models never carry a raid.
    models = (model(16, road, 2) * 2 + model(16, patrol, 2) + model(16, road, 8)
              + model(4, (local, local)) + model(2, (6, 6)) * 2)
    # place_trams keeps the prototype look. Bank 7 is the tram in our
    # vehicle art and the one street_draw orients along the tracks.
    tram = bytearray(entity(8, 132))
    struct.pack_into("<H", tram, 3, 7)
    vehicles = (models + entity(9, 159) + entity(10, 131) * 4 + one + tram
                + one + entity(12, 131) + one + entity(13, 132, 1))
    streets = streets_table()
    labels = streets["vertical"][:width + 1] + streets["horizontal"][:height + 1]
    names = b"".join(bytes([len(s)]) + s.encode("ascii") for s in labels)
    # Territory grids are used in place by the builder, not resized.
    def grid(w, h):
        n = (w * h + 7) // 8
        return words(w, h, n) + bytes(n)

    # A blank tree never runs a handler. Mirror GoalTree::set_root on a
    # fresh tree: goal 49 gets id one, a count and a presence bit. Its
    # children are created by the first AI turn, not stored in the seed.
    root = 49
    counts = [int(k == root) for k in range(61)]
    node = words(1, 0, root) + bytes(3 + 8 + 1)  # flags, priority, payload, child count
    tree = one + node + bytes(counts) + one
    gang = (bytes(3 * 14 + 2 * 6) + words(*counts) + bytes(500 - 54 - 61 * 4)
            + grid(width, height) * 2 + grid(width * 5, height * 5)
            + entity(30, 768 - 536 - (4 + 61 + 4), 33) + tree + bytes(26 * 4 + 4))
    # One unassigned lieutenant supplies the area grid for new crews.
    lieutenant = entity(31, 140 + 46, 9) + grid(width, height) + bytes(40)
    version = b"V1.0b1-OpenGOC-seed\0"
    chunks = {
        0: bytes(326), 1: economy, 2: city, 3: bytes(4 * width * height),
        4: bitmap * (2 * NAME_GROUPS) + bytes(40), 5: population,
        6: bytes([0, 0, 1, 2, 3]) + bytes(4) + gang, 7: gang, 8: gang, 9: gang,
        10: agencies, 11: walking_quarters(), 12: bytes(883 + 33 + 4 * 8 + member_refs), 13: names, 14: vehicles,
        15: one + b"\x1f" + lieutenant + words(0), 16: words(0), 18: bytes(16 + 8 * 24 * 4),
        19: words(0, 0, 0), 20: words(0), 21: bytes(1),
        22: one + entity(21, 89) + one + entity(22, 89),
        23: bytes(27), 24: words(len(version)) + version, 25: settings + bytes(2),
    }
    return words(len(chunks)) + b"".join(bytes([i]) + words(0, len(data)) + data for i, data in chunks.items())


def organiser_layout():
    from pack_layout import book
    return book()


def encounter_classes():
    """Choose skills by job intent. Administrative and reserved jobs use management."""
    classes = bytearray(64)
    # Routine guarding and collection stay with the manager. Negotiators
    # handle demands, and the mobile crew escorts contraband shipments.
    for job in (7, 17, 18, 19):
        classes[job] = 1
    for job in (14, 20, 21, 23, 24, 25, 26, 27, 28, 31):
        classes[job] = 2
    return bytes(classes)


def exe_text():
    import json
    from pack_words import catalogue
    return json.dumps(catalogue(), sort_keys=True, indent=2) + "\n"


def tooltip_index():
    from pack_tooltips import index_and_data
    return index_and_data()[0]


def tooltip_data():
    from pack_tooltips import index_and_data
    return index_and_data()[1]


FAMILIES = {
    "UI_LAYOUT": organiser_layout,
    "EXE_TEXT": exe_text,
    "TOOLTIPS": tooltip_index,
    "TOOLTIPS_DAT": tooltip_data,
    "ORDER_SKILLS": lambda: (pathlib.Path(__file__).resolve().parents[1] / "docs/player/order-skills.md").read_text(encoding="ascii"),
    "EXE_RULES": encounter_classes,
    "SCENARIO_STATE": scenario_template,
    "HIT_TABLE": hit_table_text,
    "DAMAGE_TABLE": damage_table_text,
    "BUSINESS_SUSPICION": suspicion_text,
    "INCOME_GROUPS": income_text,
    "CART": cart_text,
    "CHARACTER_GENERATION": character_generation_text,
    "HOODS": hoods_text,
    "NAMES": names_text,
    "ILLEGAL_ECONOMICS": illegal_economics_text,
    "ILLEGAL_PROFIT": illegal_profit_text,
    "CRIME": crime_text,
    "MARKET_SHARE": market_share_text,
    "LAND_VALUE_REDUCTIONS": land_value_reductions_text,
    "STREETS": streets_text,
    "CONSTANTS": constants_text,
    "ECONOMICS": economics_text,
    "RUNNING_COSTS": running_costs_text,
    "EMPTY_LAND_COST": empty_land_cost_text,
    "LAST_WEEK_REPORT": last_week_report_text,
    "REPORT_MESSAGES": report_messages_text,
    "DEFAULT_HST": default_hst_text,
    "ACTIONS": actions_text,
    "SCENARIO": scenario_text,
    "SCENARIO_MULTIPLAYER": scenario_multiplayer_text,
    "TUTORIAL": tutorial_text,
    "HEADS": heads_text,
    "LOCATIONS": locations_text,
    "DAMAGE_DAT": marker_damage_text,
}


def target(fam):
    """The pack path of a family, relative to the pack root."""
    if fam == "UI_LAYOUT":
        return "world/book.bin"
    if fam == "EXE_RULES":
        return "world/encounters.bin"
    if fam == "ORDER_SKILLS":
        return "Help/order-skills.md"
    if fam == "EXE_TEXT":
        return "world/words.json"
    if fam == "TOOLTIPS":
        return "Help/Tooltips.idx"
    if fam == "TOOLTIPS_DAT":
        return "Help/Tooltips.dat"
    if fam == "SCENARIO_STATE":
        return "Scenarios/" + SCENARIO_LIST[0][2]
    if fam == "NAMES":
        return "world/names.json"
    if fam in ("HEADS", "LOCATIONS", "DAMAGE_DAT"):
        return {"HEADS": "world/heads.json", "LOCATIONS": "world/locations.json", "DAMAGE_DAT": "world/damage.json"}[fam]
    return "world/streets.json" if fam == "STREETS" else f"tables/{fam}.txt"


KNOB_FAMILIES = ("CONSTANTS", "ECONOMICS", "RUNNING_COSTS", "EMPTY_LAND_COST", "INCOME_GROUPS")  # their text takes `knobs=`


def parse_knobs(text):
    out = {}
    for item in [t for t in text.split(",") if t]:
        name, _, val = item.partition("=")
        if not val.lstrip("-").isdigit():
            raise ValueError(f"knob {item!r} is not name=number")
        out[name] = int(val)
    return out


def omit_generated_music(out):
    """Only a full independent build converts the copied art pack to effects only."""
    manifest = out / "manifest.toml"
    if not manifest.is_file():
        return
    if manifest.is_symlink():
        raise ValueError("Use a local copy of the generated manifest")
    text = manifest.read_text(encoding="utf-8")
    if 'id = "opengoc-placeholder"' not in text.splitlines():
        return
    music = out / "Music"
    if music.is_symlink() or music.resolve() != out.resolve() / "Music":
        raise ValueError("Use a local copy of the generated Music folder")
    if music.is_dir():
        for track in range(8):
            (music / f"{track}.mp3").unlink(missing_ok=True)
        if not any(music.iterdir()):
            music.rmdir()
    text = text.replace(', "music"]', ']').replace("Procedural effects and six compositions", "Procedural effects")
    manifest.write_text(text, encoding="utf-8")


def write_pack(out, families=None, knobs=None):
    """Writes every family, or the named ones; `CONSTANTS` is expanded from `knobs` (the knob sheet defaults when None)."""
    out = pathlib.Path(out)
    written = []
    for fam in families or FAMILIES:
        if fam not in FAMILIES:
            raise ValueError(f"unknown family {fam}; known: {', '.join(FAMILIES)}")
        path = out / target(fam)
        path.parent.mkdir(parents=True, exist_ok=True)
        if fam == "SCENARIO_STATE":
            for start in CITY_STARTS:
                template = path.parent / start.file
                template.write_bytes(scenario_template(start))
                written.append(template)
            continue
        if fam == "LOCATIONS":
            tiles = out / "Graphics/Map Graphics"
            locations = rendered_locations() if (tiles / "street-variants.tsv").is_file() else locations_table()
            if (tiles / "roof-variants.tsv").is_file():
                fit_rooftops(locations)
            if (tiles / "street.pal").is_file() and (tiles / "street-variants.tsv").is_file():
                from blender.vehicles import independent
                from blender.buildings import street_landmarks
                street_landmarks.finish(tiles, locations)
                independent.finish(tiles)
            text = locations_text(locations)
        else:
            text = FAMILIES[fam](knobs=knobs) if fam in KNOB_FAMILIES else FAMILIES[fam]()
        # The printed kit bakes idle keys into strips. Register its separate
        # faces against this book, never against the install's coordinates.
        ui = out / "Graphics/Interface"
        if fam == "UI_LAYOUT" and (ui / "print-ui").is_file() and (ui / "boxed-pay").is_file():
            from ui_art import registration
            registration.fit_book(ui, text)
        path.write_bytes(text if isinstance(text, bytes) else text.encode("ascii"))
        written.append(path)
    if not families:
        omit_generated_music(out)
        # The menu's Overview slides: our own words on the pack's own Tutorials backdrop (skipped without it).
        from ui_art import lessons
        if lessons.write(out):
            written.append(out / lessons.LIST)
    return written


def choose_starts(starts, accepts, limit=65536):
    """Try seeds in order. A failed search must leave the previous list intact."""
    selected = {}
    for start in starts:
        for offset in range(limit):
            seed = (start.seed + offset) & 0xffffffff
            if seed in selected.values():
                continue
            candidate = start._replace(seed=seed)
            if all(accepts(candidate, mode) for mode in ("recommended", "original")):
                selected[start.file] = seed
                break
        else:
            raise RuntimeError(f"{start.file}: no suitable start in {limit} seeds")
    return selected


def screen_starts(executable):
    """Run the actual city builder in fresh processes with no player settings."""
    import os
    import subprocess
    import tempfile

    exe = executable.resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        write_pack(root)
        scenarios = (root / target("SCENARIO_STATE")).parent
        (root / "actors.json").write_text('{"generated":"procedural-v2"}', encoding="ascii")

        def accepts(start, mode):
            (scenarios / start.file).write_bytes(scenario_template(start))
            env = dict(os.environ, OPENGOC_SCREEN_FILE=start.file, OPENGOC_SCREEN_FIXES=mode,
                       OPENGOC_SCREEN_SEED=str(start.seed))
            run = subprocess.run([exe, "--ignored", "--exact", "pack_table_tests::screen_generated_start",
                                  "--nocapture"], cwd=root, env=env, capture_output=True)
            results = [line for line in run.stdout.splitlines() if line.startswith(b"SCREEN ")]
            if run.returncode or len(results) != 1:
                raise RuntimeError(f"{start.file} seed {start.seed}: expected one screen result\n"
                                   + (run.stdout + run.stderr).decode(errors="replace"))
            result = results[0].decode()
            print(start.file, start.seed, mode, result, flush=True)
            if result.startswith("SCREEN reject "):
                return False
            if not result.startswith("SCREEN accept "):
                raise RuntimeError(result)
            return True

        selected = choose_starts(CITY_STARTS, accepts)
    if selected != SEEDS:
        with tempfile.NamedTemporaryFile(dir=SEED_FILE.parent, mode="w", encoding="ascii", delete=False) as f:
            json.dump(selected, f, indent=2)
            f.write("\n")
        pathlib.Path(f.name).replace(SEED_FILE)
        SEEDS.update(selected)
        CITY_STARTS[:] = [s._replace(seed=selected[s.file]) for s in CITY_STARTS]


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("output", help="pack directory to write into (tables/<ID>.txt, world/names.json, world/streets.json)")
    ap.add_argument("--families", default="", help="comma list of families (default: all)")
    ap.add_argument("--screen-starts", type=pathlib.Path, metavar="GAME_TEST",
                    help="screen default starts in both fix modes and update independent_seeds.json")
    ap.add_argument("--knobs", default="", help="CONSTANTS knob sheet, name=number,...: " + ", ".join(
        f"{k} (default {v[0]})" for k, v in {**CONSTANTS_KNOBS, **ECONOMY_KNOBS}.items()))
    args = ap.parse_args()
    if args.screen_starts:
        if args.families or args.knobs:
            ap.error("--screen-starts requires the complete default pack")
        screen_starts(args.screen_starts)
    for path in write_pack(args.output, [f for f in args.families.split(",") if f], parse_knobs(args.knobs)):
        print(path)


if __name__ == "__main__":
    main()
