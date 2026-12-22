# SPDX-License-Identifier: GPL-3.0-or-later
"""Forty-eight liveries, one per wall choice of the street pack. No Blender or Pillow.

The game picks one of 48 columns from a building's address and uses it for every floor,
so masonry, trim and joinery are chosen here once per column and shared by all modules.
What a floor *is* (shop, flats, factory loft...) comes from the module.
"""
from typing import NamedTuple

COLUMNS = 48


class Look(NamedTuple):
    wall: str     # masonry or boarding, a key of kit.MASONRY
    trim: str     # sills, lintels and string courses
    accent: str   # voussoirs, quoins and panels
    sash: str     # window joinery
    door: str
    metal: str    # cornice, gutters and shopfront iron
    shop: str     # painted timber of the shopfront
    cloth: str    # awning
    stripe: str
    slate: str    # pitched roof covering
    head: str     # window heads: flat, segment, round, hood
    bays: int     # rhythm of the upper windows, 0 to 3
    name: str     # painted on the fascia; surnames only, never a trade


RED = ('brick_red', 'limestone', 'limestone', 'cream', 'oak', 'bottle')
BRIGHT = ('brick_cherry', 'cream', 'limestone', 'white', 'oak', 'cream')
OXBLOOD = ('brick_oxblood', 'limestone', 'brownstone_lit', 'sand', 'bottle', 'black')
ORANGE = ('brick_orange', 'limestone', 'brick_red', 'sand', 'oak', 'bronze')
BUFF = ('brick_buff', 'brownstone', 'brick_red', 'bottle', 'oxblood', 'bottle')
BROWN = ('brick_brown', 'limestone', 'brick_orange', 'cream', 'oxblood', 'bronze')
PALE = ('brick_cream', 'limestone', 'terracotta', 'bottle', 'oak', 'bottle')
STONE = ('ashlar_lime', 'limestone', 'limestone', 'bronze', 'oak', 'verdigris')
BROWNSTONE = ('ashlar_brown', 'brownstone_lit', 'brownstone', 'cream', 'oak', 'black')
WHITE = ('board_white', 'white', 'white', 'white', 'bottle', 'white')
OCHRE = ('board_ochre', 'white', 'white', 'white', 'oxblood', 'white')
SAGE = ('board_sage', 'cream', 'cream', 'cream', 'oxblood', 'cream')

# Shopfront joinery, awning and stripe.
FRONTS = (
    ('bottle', 'bottle', 'cream'), ('oxblood', 'oxblood', 'cream'), ('oak', 'rust', 'cream'),
    ('black', 'canvas', 'bottle'), ('cream', 'bottle', 'bottle'), ('navy', 'canvas', 'rust'),
)
NAMES = ('KELLER & CO', 'BAXTER BROS', 'LINDQVIST', 'MARCHETTI', 'HOBBS & SON', 'A. ROSEN', 'DOYLE & CO', 'WHITLOCK',
         'VAN HOUTEN', 'PELL & PELL', 'ZIEGLER', 'TROWBECK', 'OSTROW BROS', 'J. FENWICK', 'CASTELVI', 'HARKNELL',
         'NOVOTNY', 'M. ABELSON', 'STURGIS & CO', 'QUIMBY', 'BRANDT BROS', 'E. HOLLOWAY', 'PASTERNAK', 'THORNBURY')
HEADS = ('segment', 'flat', 'round', 'hood', 'segment', 'flat')
SLATES = ('slate', 'copper', 'slate_blue', 'slate', 'tile', 'slate_blue', 'slate', 'slate')

# Half of the walls are reds; pale stone and boarding turn up about once per block.
SETS = (
    (RED, ORANGE, OXBLOOD, BUFF, BRIGHT, BROWN, STONE, RED),
    (BUFF, RED, BRIGHT, BROWN, ORANGE, OXBLOOD, RED, WHITE),
    (BRIGHT, OXBLOOD, STONE, RED, BUFF, ORANGE, RED, BROWNSTONE),
    (RED, ORANGE, BROWN, PALE, OXBLOOD, RED, ORANGE, BUFF),
    (BUFF, BRIGHT, RED, OXBLOOD, STONE, SAGE, BROWN, RED),
    (OXBLOOD, RED, OCHRE, BUFF, BROWNSTONE, BRIGHT, STONE, RED),
)


# Boarding is for homes. The same address shows brick where the part is a shop or a factory.
HOMES = ('walkup', 'flats', 'balcony', 'loft', 'cafe', 'rowhouse', 'terrace')
INSTEAD = {WHITE: PALE, OCHRE: BUFF, SAGE: BRIGHT}


def look(column, part=None):
    row, i = divmod(column, 8)
    base = SETS[row][i]
    if part not in HOMES:
        base = INSTEAD.get(base, base)
    head = HEADS[(row + i//3) % len(HEADS)]
    if base[0].startswith('board'):
        head = 'flat'
    return Look(*base, *FRONTS[(i + 2*row) % len(FRONTS)], SLATES[(i + 3*row) % len(SLATES)],
                head, (i + row) % 4, NAMES[(5*column + row) % len(NAMES)])


# Every module replaced by the option, drawn once per column.
WALLS = ('shop', 'walkup', 'storey', 'attic', 'flats', 'balcony', 'loft', 'cafe', 'depot', 'mill',
         'bank', 'office', 'rowhouse', 'terrace', 'works', 'hall', 'lantern', 'annex', 'mezzanine')
# Two runs of the ordinary shop cells stand under housing and under factory floors only.
FRONTS_OF = {'walkup': ('shop', 1583, 1604), 'bank': ('shop', 1153, 1174)}
# The street table shares its roof cells within six closed sets. A building that swaps one roof for
# another when the view turns stays inside a set, so each set can have an arrangement of its own:
# modules, first and last piece number, offset into the eight plans.
CAPS = {
    'flat-a': ('roof', 2279, 2299, 0), 'flat-b': ('tar', 1386, 2180, 3), 'flat-c': ('tar', 2253, 2278, 6),
    'hip-a': ('pitched mansard', 2181, 2216, 0), 'hip-b': ('pitched mansard', 2217, 2252, 3),
    'hip-c': ('mansard', 2300, 2335, 5),
}
# One picture for all addresses, as in the ordinary kit.
SINGLE = ('penthouse', 'tower', 'west')


def plan(name, column):
    """Which of the eight roof arrangements a set shows for a column."""
    return (5*column + column//8 + CAPS[name][3]) % 8


def renders():
    """(picture name, part, column) in pack order."""
    for part in (*WALLS, *CAPS):
        for column in range(COLUMNS):
            yield f'opus-{part}-{column}', part, column
    for part in SINGLE:
        yield f'opus-{part}', part, 0


def owner(module, piece):
    """The part that draws one piece of an ordinary module."""
    for part, (names, first, last, *_) in (*FRONTS_OF.items(), *CAPS.items()):
        if module in names.split() and first <= piece <= last:
            return part
    return module


def modules(part):
    """The ordinary modules to search for a part's pieces; the first one gives the frame."""
    names = [part] if part not in CAPS and part != 'walkup' else []
    for table in (FRONTS_OF, CAPS):
        if part in table:
            names += table[part][0].split()
    return tuple(names)
