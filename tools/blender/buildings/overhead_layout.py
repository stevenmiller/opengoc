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


def paving_joints(n):
    """Each ten-pixel flag owns its north and west joint, including across tiles."""
    quads = QUADS[n].split()
    for q in quads:
        x, y = 10 * (q[1] == 'r'), 10 * (q[0] == 'b')
        # A kerb already separates the paving from the road.
        if not y or 't'+q[1] in quads:
            yield x, y, x+10, y+1
        if not x or q[0]+'l' in quads:
            yield x, y, x+1, y+10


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


# How far the water still shows on either side of a bridge, in plan pixels.
BRIDGES = {37: 2, 40: 11}
CANAL = 6                   # from the edge of the tile to the water, past two pixels of coping
# Blocks that show a framed picture instead of their roofs, and the picture (map_marks.py).
PICTURES = {4: 'radio', 6: 'bolt', 7: 'papers', 9: 'anchor', 42: 'flag', 43: 'cross', 44: 'badge', 45: 'tools',
            46: 'helmet', 47: 'mailbox', 48: 'mask', 49: 'books', 50: 'dollar', 51: 'scales', 52: 'bath',
            53: 'handshake', 54: 'dossier', 55: 'bed', 56: 'doll', 57: 'easel'}


def canal_rows(n, water):
    """Half-open spans on the native plan grid, counting rows upwards.

    The stone bed shows two pixels beyond the water, joined edge to edge
    on the diagonals.
    """
    inset = CANAL if water else CANAL - 2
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
            left = max(0, inset - y)
            right = min(end, 2*end - (5 if water else 6) - y)
            if n in (23, 24):
                left, right = PLAN_SIZE-right, PLAN_SIZE-left
            yield PLAN_SIZE-1-y if n in (22, 23) else y, left, right


def plan_name(n):
    return f'plan-{n:02d}.png'


def lowborder_name(n):
    return f'lowborder-{n}.png'


# Where an overlay colour replaces the picture: rectangles (x0, y0, x1, y1) of the printed pixels.
# The rest of the roof (kerbs, stacks, window frames) stays drawn over the tint.
def _pave(n):
    """The flags of each paved quarter, not their kerb."""
    quads = QUADS[n].split()
    for q in quads:
        x0, y0 = (0 if q[1] == 'l' else 10), (0 if q[0] == 't' else 10)
        x1, y1 = x0 + 10, y0 + 10
        if q[0] + ('r' if q[1] == 'l' else 'l') not in quads:
            x0, x1 = (x0, x1-3) if q[1] == 'l' else (x0+3, x1)
        if ('b' if q[0] == 't' else 't') + q[1] not in quads:
            y0, y1 = (y0, y1-3) if q[0] == 't' else (y0+3, y1)
        # Leave the outer line of the tile so that neighbours keep their joint.
        yield max(1, x0), max(1, y0), min(19, x1), min(19, y1)


_STEPS = [(2, 2, 18, 7), (2, 9, 18, 12), (3, 15, 8, 18), (11, 15, 16, 18)]
ROOF_KEYS = {n: list(_pave(n)) for n in QUADS}
ROOF_KEYS.update({
    19: [(1, 1, 19, 19)],
    57: [(2, 2, 18, 18, (9, 2, 12, 6), (8, 15, 10, 18))],
    58: [(1, 2, 18, 18, (5, 5, 16, 16))],
    59: _STEPS, 80: _STEPS,
    70: [(3, 4, 8, 7), (11, 4, 16, 7), (2, 8, 18, 12), (2, 14, 18, 18)],
    81: [(3, 4, 8, 7), (11, 4, 16, 7), (2, 8, 18, 12), (2, 14, 18, 18)],
    71: [(2, 2, 11, 18, (2, 9, 6, 18))], 82: [(2, 2, 11, 18, (2, 9, 6, 18))],
    72: [(9, 2, 18, 18, (14, 3, 18, 11))], 83: [(9, 2, 18, 18, (14, 3, 18, 11))],
    73: [(2, 2, 18, 18, (2, 2, 7, 8), (15, 13, 18, 18))], 84: [(2, 2, 18, 18, (2, 2, 7, 8), (15, 13, 18, 18))],
    75: [(2, 2, 18, 17, (2, 2, 8, 8), (2, 12, 8, 17), (15, 2, 18, 6))],
    85: [(2, 2, 18, 17, (2, 2, 8, 8), (2, 12, 8, 17), (15, 2, 18, 6))],
    78: [(2, 2, 13, 18)],
})
_HOUSES = [(x, y, x+7, y+7) for x in (4, 12, 21) for y in (4, 12, 21) if (x, y) != (12, 12)]
_LINESIDE = [(x, y, x+7, y+7) for x in (4, 21) for y in (4, 12, 21)]
PLAN_KEYS = {
    0: [(11, 3, 20, 29)], 5: [(4, 12, 28, 21)], 8: [(4, 4, 12, 28), (4, 19, 28, 28), (15, 5, 26, 17)],
    10: [(3, 3, 10, 29), (12, 3, 19, 29), (21, 3, 28, 29)], 11: [(4, 3, 20, 29), (22, 3, 28, 29)],
    12: [(4, 4, 28, 12), (4, 20, 28, 28)], 13: [(4, 4, 14, 28), (20, 3, 27, 29)], 14: [(4, 4, 28, 28)],
    38: [(4, 4, 8, 28), (22, 4, 26, 28)], 61: [(0, 0, 11, 32), (21, 0, 32, 32)],
    **{n: _HOUSES for n in COURTS}, **{n: _LINESIDE for n in (39, 58, 59, 60)},
    **{n: [(5, 5, 27, 27)] for n in (*range(25, 34), *range(62, 68))},
    **{n: [(4, 12, 28, 21)] for n in (68, 69, 70)},
}


def keyed(spec, x, y):
    """Is this pixel inside one of the rectangles, and outside the holes listed after its four numbers?"""
    def inside(box):
        return box[0] <= x < box[2] and box[1] <= y < box[3]
    return any(inside(box[:4]) and not any(inside(hole) for hole in box[4:]) for box in spec)
