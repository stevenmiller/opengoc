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


RED = ('brick_red', 'limestone', 'limestone', 'cream', 'oak', 'bottle')
BRIGHT = ('brick_cherry', 'cream', 'limestone', 'white', 'oak', 'cream')
OXBLOOD = ('brick_oxblood', 'limestone', 'brownstone_lit', 'sand', 'bottle', 'black')
ORANGE = ('brick_orange', 'limestone', 'brick_red', 'sand', 'oak', 'bronze')
BUFF = ('brick_buff', 'brownstone', 'brick_red', 'bottle', 'oxblood', 'bottle')
BROWN = ('brick_brown', 'limestone', 'brick_orange', 'cream', 'oxblood', 'bronze')
TAN = ('brick_tan', 'limestone', 'brick_brown', 'timber', 'timber', 'black')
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
HEADS = ('segment', 'flat', 'round', 'hood', 'segment', 'flat')
SLATES = ('slate', 'copper', 'slate_blue', 'slate', 'tile', 'slate_blue', 'slate', 'slate')

# Half of the walls are reds; pale stone and boarding turn up about once per block.
# A medium brown always stands between two clear reds.
SETS = (
    (RED, TAN, OXBLOOD, BUFF, BRIGHT, BROWN, STONE, TAN),
    (BUFF, RED, TAN, BRIGHT, BROWN, OXBLOOD, TAN, WHITE),
    (BRIGHT, TAN, STONE, RED, BUFF, ORANGE, BROWN, BROWNSTONE),
    (RED, TAN, BROWN, PALE, OXBLOOD, TAN, ORANGE, BUFF),
    (BUFF, BRIGHT, TAN, OXBLOOD, STONE, SAGE, BROWN, RED),
    (OXBLOOD, TAN, OCHRE, BUFF, BROWNSTONE, BRIGHT, STONE, TAN),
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
                head, (i + row) % 4)


# Every module replaced by the option, drawn once per column.
WALLS = ('shop', 'walkup', 'storey', 'attic', 'flats', 'balcony', 'loft', 'cafe', 'depot', 'mill',
         'bank', 'office', 'rowhouse', 'terrace', 'works', 'hall', 'lantern', 'annex', 'mezzanine',
         'plain', 'grille', 'parlour', 'arcade', 'portal', 'twin', 'colonnade')
# Runs of the ordinary shop and storey cells with a front of their own: the module and the first and last
# piece numbers. The rest of the shops keep the awnings, the rest of the storeys the tall sashes.
FRONTS_OF = {
    'walkup': ('shop', (1583, 1604)),           # rooms over a yard, only ever under `twin`
    'bank': ('shop', (1153, 1174)),             # only ever under factory floors
    'plain': ('shop', (682, 702)),
    'grille': ('shop', (856, 876), (1070, 1090)),
    'parlour': ('shop', (1794, 1814), (1830, 1830), (1847, 1863)),
    'arcade': ('shop', (722, 742), (1111, 1133), (1731, 1751), (1877, 1897)),
    'portal': ('shop', (813, 833)),
    'twin': ('storey', (2502, 2520)),
    'colonnade': ('storey', (2336, 2353), (2426, 2443)),
}
# The street table shares its roof cells within six closed sets. A building that swaps one roof for
# another when the view turns stays inside a set, so each set is one kind of roof: the steep hip with
# dormers, the low hip, the paved deck, the glazed shed, the two brick blocks and the gravel deck.
# Modules, first and last piece number, offset into the eight plans. A `-turned` set is the same roof from
# the other side: its pieces take the place of the first set's when the view turns. The low hip and the paved
# deck share cells between their two views, so they show one picture in both.
CAPS = {
    'steep': ('roof', 2279, 2299, 0), 'low': ('tar', 1386, 2180, 3),
    'paved': ('tar', 2253, 2278, 6),
    'shed': ('pitched', 2199, 2216, 0), 'shed-turned': ('mansard', 2181, 2198, 0),
    'blocks': ('pitched', 2235, 2252, 3), 'blocks-turned': ('mansard', 2217, 2234, 3),
    'gravel': ('mansard', 2300, 2317, 5), 'gravel-turned': ('mansard', 2318, 2335, 5),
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
    for part, (name, *spans) in FRONTS_OF.items():
        if module == name and any(first <= piece <= last for first, last in spans):
            return part
    for part, (name, first, last, _) in CAPS.items():
        if module == name and first <= piece <= last:
            return part
    return module


def modules(part):
    """The ordinary modules to search for a part's pieces; the first one gives the frame."""
    if part in CAPS:
        return CAPS[part][:1]
    if part in FRONTS_OF:
        return tuple(dict.fromkeys((FRONTS_OF[part][0], *([part] if part == 'bank' else []))))
    return (part,)
