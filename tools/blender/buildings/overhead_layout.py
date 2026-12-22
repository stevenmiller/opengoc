# SPDX-License-Identifier: GPL-3.0-or-later
"""Numbers shared by overhead.py (Blender) and overhead_convert.py (Pillow). No Blender or Pillow here."""

ROOFS, BORDERS, PLAN, LOWBORDERS = 89, 8, 80, 8     # pieces supplied; the rest of each bank stays as generated
ROOF_SIZE, PLAN_SIZE = 20, 32                        # output pixels of one piece
SAMPLES = 8                                          # render pixels per output pixel
# Family and selector, not global roof numbers: many unrelated buildings share those.
LANDMARKS = [(8, i) for i in range(14)] + [(7, 0), (7, 1), (7, 2), (6, 152)]
LANDMARKS += [(3, i) for i in (31, 67, 68, 103, *range(117, 150))]


def landmark_name(group, key):
    return f'landmark-{group}-{key}'

# Pieces 0-18 of the rooftop bank are quarter masks of the tile (top/bottom + left/right) that carry
# pavement; the rest of the tile is road. Numbers are the renderer's, not a statement of meaning.
QUADS = {0: 'tl bl', 1: 'tr br', 2: 'tl tr', 3: 'bl br', 4: 'bl', 5: 'br', 6: 'tr', 7: 'tl',
         8: 'tl bl', 9: 'tr br', 10: 'tl tr', 11: 'bl', 12: 'br', 13: 'tl',
         14: 'tl bl br', 15: 'tr bl br', 16: 'tl tr br', 17: 'tl tr bl', 18: 'tl tr bl br'}
# Raised railway pieces: the deck is drawn keyed over the street below, so the sides are transparent.
RAIL_ROOFS = (61, 64, 65, 88)
# Pieces the overlay keys out as one lot of land: lawns, then roofs.
LAWNS = tuple(range(25, 37)) + (23,)
WATER = tuple(range(37, 57))

# Three spare pairs per repeatable roof or lawn. Keep the spire and track fixed.
REPEATS = (57, 58, 59, 60, 62, 63, 66, 68, 69, 70, 71, 72, 73, 74, 75, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87)
GRASS_START = ROOFS + 3*len(REPEATS)
VARIANTS = {n: tuple(range(ROOFS + 3*i, ROOFS + 3*i + 3)) for i, n in enumerate(REPEATS + LAWNS)}


def roof_name(n):
    # Older render folders may have surplus numbered building roofs.
    # Don't pick those up as grass when converting a cached kit.
    if n >= GRASS_START:
        return f'roof-lawn-{n}.png'
    return f'roof-{n:02d}.png'


def border_name(n):
    return f'border-{n}.png'


# Order in the optional raw bank of 24px plan interiors (game::plan::court).
COURTS = (1, 2, 3, 15, 16, 17, 18)


def court_plots():
    """Eight street fronts around a recessed centre, in native plan pixels.

    The 24 px court begins four pixels in. One plot is also the unit of
    the single and three-plot landmark stamps placed over these roofs.
    """
    for y in (4, 12, 20):
        for x in (4, 12, 20):
            if (x, y) != (12, 12):
                yield x, y


# Position of the outer rail from the nearest bank, in plan pixels.
BRIDGES = {37: 6, 40: 10}


def canal_rows(n, water):
    """Half-open spans on the native plan grid, counting rows upwards.

    The stone bed shows one pixel beyond the water. On the diagonals it
    needs two steps to keep the coping joined edge to edge, not tip to tip.
    """
    inset = 5 if water else 4
    end = PLAN_SIZE - inset
    if n == 19:
        for y in range(PLAN_SIZE):
            yield y, inset, end
    elif n == 20 or n in BRIDGES:
        for y in range(inset, end):
            if n in BRIDGES:
                edge = BRIDGES[n]
                yield y, 0, edge
                yield y, PLAN_SIZE-edge, PLAN_SIZE
            else:
                yield y, 0, PLAN_SIZE
    else:
        # Draw one turn open to the left and bottom. Bevel both the
        # inside toe and the far shoulder, then reflect for the other turns.
        for y in range(end):
            left = max(0, (5 if water else 3) - y)
            right = min(end, 2*end - 6 - y)
            if n in (23, 24):
                left, right = PLAN_SIZE-right, PLAN_SIZE-left
            yield PLAN_SIZE-1-y if n in (22, 23) else y, left, right


def plan_name(n):
    return f'plan-{n:02d}.png'


def lowborder_name(n):
    return f'lowborder-{n}.png'


# The plan blocks whose interior an overlay may tint (everything else is drawn plain over it).
PLAN_BLOCKS = (0, 1, 2, 3, 5, 10, 11, 12, 13, 14, 15, 16, 17, 18, 25, 26, 27, 28, 29, 30, 31, 32, 33,
               62, 63, 64, 65, 66, 67, 68, 69, 70)
