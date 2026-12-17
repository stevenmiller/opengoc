#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Write independently invented rules data for an asset pack (stage 5, docs/design/asset-stage5.md).

Writes the families the engine can take from a pack: the tables as `<out>/tables/<ID>.txt` (`HIT_TABLE` in step 1,
`DAMAGE_TABLE`, `BUSINESS_SUSPICION` and `INCOME_GROUPS` in step 2, `CART`, `CHARACTER_GENERATION` and `HOODS` in
step 3) and the name pools as `<out>/world/names.json` (`NAMES`, step 3). It reads no install and no game file. Every
number and word comes from the simple rules below, not from any original value; the data is NOT the original's and a
game started with it is not exact (docs/status/stage5-step1.md, stage5-step2.md, stage5-step3.md).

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

INCOME_GROUPS: 64 columns by 16 rows (land value // 16); cell(row, col) = col % 15 for rows 0 to 5 and
15 + col % 3 for rows 6 to 15 (valid groups 0 to 17).

CART: 16 attack types (ids 0 to 15 in file order), four non-empty result lists each, in file order: miss from
behind, hit from behind, miss from the front, hit from the front. A result is `id, trigger frame, wait, miss turns,
damage`; the engine's reaction code knows ids 0 to 12. For attack type t:

* miss from behind: id 7, plus id 10 when t % 3 == 0; miss from the front: id 7, plus id 10 when t % 2 == 0; all
  with frame 0, miss turns 0, damage 0;
* hit from behind: ids 0 and 1, plus 5 when t >= 8; hit from the front: ids 0, 2 and 3, plus 5 when t >= 8, plus 8
  when t % 4 == 3; all with frame 1 + t % 4, miss turns t % 2, damage 1 + t % 4 (1 to 4);
* wait is always 0.

CHARACTER_GENERATION: 20 types. For type i and skill row j (0 to 9): weight 5 + 5 * (i % 5); intelligence min
32 + 8 * (i % 8), range 64; skill min 4 * ((i + j) % 8), range 16 + 2 * ((i * j) % 9). The largest skill is 59 (the
skill scale ends at 63) and the largest intelligence 151.

HOODS: 24 predefined hoods. For hood i: gender i % 2; intelligence 96 + 6 * (i % 10); skill row j (file order)
20 + (3 * i + 5 * j) % 30; ethnic group i % 15; first name (7 * i + 3) % 200; surname (11 * i + 5) % 200; nickname
(13 * i + 1) % 200; head (5 * i) % 64; hair i % 4; eyes i % 8; nose i % 2; mouth (i // 2) % 8.

NAMES (`world/names.json`, rule names-v1; no external word list, every word below is written for this project and
carries no licence beyond the project's): 15 groups of male, female and surname lists, and a nickname list; every list
has 256 distinct entries (an index is a byte, and 256 covers any saved name pool). For group g, list kind k (0 male,
1 female, 2 surname) and entry i (0 to 255): the first syllable is ONSET[i % 16] + NUCLEUS[(i // 16 + g + k) % 16],
the ending is ENDINGS[k][(i + 3 * g) % 6] (male, female) or [(i + 3 * g) % 8] (surname), capitalised. The first
syllable is different for every i of a list, so the entries are distinct. Nickname i is ADJECTIVES[i % 16] + " " +
NOUNS[i // 16]. The `provenance` field of the file says so.

The files use the engine's table syntax (counts, lengths, cells, `#` comment lines). The limits the engine enforces on
a pack table (see crates/formats/src/tables) and the hit/damage cross-check are checked here too, so a bad rule edit
fails at generation, not at game start.

    python tools/make_data_pack.py <output-directory> [--families HIT_TABLE,DAMAGE_TABLE,...]
"""
import argparse
import pathlib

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
INCOME_COLUMNS = 64
INCOME_MAX_COLUMNS = 64
INCOME_MAX_GROUP = 17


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


def income_table():
    return [[col % 15 if row < 6 else 15 + col % 3 for col in range(INCOME_COLUMNS)] for row in range(INCOME_ROWS)]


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


def income_text(rows=None):
    rows = income_table() if rows is None else rows
    validate_income(rows)
    head = ["# Invented income groups: column count, then 16 rows (land value // 16) of one group per profit group.",
            "# Generated by tools/make_data_pack.py from a simple rule; not original data.", str(len(rows[0]))]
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


def hoods_table():
    return [[i % 2, 96 + 6 * (i % 10)] + [20 + (3 * i + 5 * j) % 30 for j in range(SKILL_ROWS)]
            + [i % 15, (7 * i + 3) % 200, (11 * i + 5) % 200, (13 * i + 1) % 200, (5 * i) % 64, i % 4, i % 8, i % 2, (i // 2) % 8]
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
NAMES_PROVENANCE = ("Generated by tools/make_data_pack.py, rule names-v1: syllables and nicknames written for this "
                    "project, no external word list and no original data.")


def name_entry(g, k, i):
    first = ONSETS[i % 16] + NUCLEI[(i // 16 + g + k) % 16]
    ends = ENDINGS[k]
    return (first + ends[(i + 3 * g) % len(ends)]).capitalize()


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


FAMILIES = {
    "HIT_TABLE": hit_table_text,
    "DAMAGE_TABLE": damage_table_text,
    "BUSINESS_SUSPICION": suspicion_text,
    "INCOME_GROUPS": income_text,
    "CART": cart_text,
    "CHARACTER_GENERATION": character_generation_text,
    "HOODS": hoods_text,
    "NAMES": names_text,
}


def target(fam):
    """The pack path of a family, relative to the pack root."""
    return "world/names.json" if fam == "NAMES" else f"tables/{fam}.txt"


def write_pack(out, families=None):
    out = pathlib.Path(out)
    written = []
    for fam in families or FAMILIES:
        if fam not in FAMILIES:
            raise ValueError(f"unknown family {fam}; known: {', '.join(FAMILIES)}")
        path = out / target(fam)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(FAMILIES[fam]().encode("ascii"))
        written.append(path)
    return written


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("output", help="pack directory to write into (tables/<ID>.txt, world/names.json)")
    ap.add_argument("--families", default="", help="comma list of families (default: all)")
    args = ap.parse_args()
    for path in write_pack(args.output, [f for f in args.families.split(",") if f]):
        print(path)


if __name__ == "__main__":
    main()
