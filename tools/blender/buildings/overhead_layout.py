# SPDX-License-Identifier: GPL-3.0-or-later
"""Numbers shared by overhead.py (Blender) and overhead_convert.py (Pillow). No Blender or Pillow here."""

ROOFS, BORDERS, PLAN, LOWBORDERS = 89, 8, 80, 8     # pieces supplied; the rest of each bank stays as generated
ROOF_SIZE, PLAN_SIZE = 20, 32                        # output pixels of one piece
SAMPLES = 8                                          # render pixels per output pixel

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

# Three spare pairs for each repeatable roof. Keep the spire, track and ground fixed.
REPEATS = (57, 58, 59, 60, 62, 63, 66, 68, 69, 70, 71, 72, 73, 74, 75, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87)
VARIANTS = {n: tuple(range(ROOFS + 3*i, ROOFS + 3*i + 3)) for i, n in enumerate(REPEATS)}


def roof_name(n):
    return f'roof-{n:02d}.png'


def border_name(n):
    return f'border-{n}.png'


def plan_name(n):
    return f'plan-{n:02d}.png'


def lowborder_name(n):
    return f'lowborder-{n}.png'


# The plan blocks whose interior an overlay may tint (everything else is drawn plain over it).
PLAN_BLOCKS = (0, 1, 2, 3, 5, 10, 11, 12, 13, 14, 15, 16, 17, 18, 25, 26, 27, 28, 29, 30, 31, 32, 33,
               62, 63, 64, 65, 66, 67, 68, 69, 70)
