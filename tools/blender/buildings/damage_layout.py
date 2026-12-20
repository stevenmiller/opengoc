# SPDX-License-Identifier: GPL-3.0-or-later
"""Street repair kit. Piece IDs in screen strips, as in buildings.layout."""
from . import layout

# Only the replaced cells change. E.g. a smash can affect one window in a
# shop while the other window is still in the regular building kit. Some
# cuts are shared by both states; keep the broken (unlit) version there.
CUTS = {
    'shop': [(703, '- 05 0135 - 3'), (743, '- 45 12345 1234'), (788, '- 025 0235 23'),
             (834, '045 012345 012345 012345 1'), (877, '- 0245 012345 13'),
             (928, '- 01245 012345 35'), (981, '0 01245 012345 1234'),
             (1036, '- 01245 012345 1235'), (1091, '- 124 1234 123'),
             (1134, '04 012345 012345 12345'), (1175, '- 1245 1235'),
             (1605, '0 01 01 01'), (1815, '- 01245 012345 1235'), (1864, '- 045 012345 1234')],
    'shop-burnt': [(710, '0 025 0235 235 3'), (754, '- 1245 12345 1235'),
                   (797, '0 02345 012345 1234'), (889, '- 012345 012345 1235 3'),
                   (941, '04 012345 012345 1235'), (997, '04 01245 012345 1234 3'),
                   (1051, '04 01245 012345 12345 3'), (1101, '- 124 1234 123'),
                   (1183, '0 01245 01234 134 3'), (1612, '- 0 01 1'), (1831, '- 01245 012345 12345')],
    'depot': [(1488, '- 012 0135 1')], 'depot-burnt': [(1496, '045 012345 012345 1235')],
    'flats': [(1538, '0 012 012 2')], 'flats-burnt': [(1546, '0 012 012 0123 13')],
    'cafe': [(1569, '- 02 012')], 'cafe-burnt': [(1574, '0 012 012 12')],
    'bank': [(2058, '0 0124 1235')], 'hall': [(1238, '0 01 012 01')],
    'civic': [(1366, '04 012345 012345 12345')], 'corner': [(1946, '045 012345 012345 12345 3')],
    'collapse': [(1716, layout.DIAMOND)],
    # The first course includes the common front edge of all four variations.
    'heap': [(2683, '2 23 02345 012345 012345 12345 3')],
    'heap-left': [(2709, '2 0123 012345 012345 012345')],
    'heap-right': [(2732, '2 234 02345 012345 012345')],
    'heap-both': [(2753, '2 01234 012345 012345 012345')],
    'wall-left': [(2777, '2 0123 0123 0123 012 1')],
    'wall-right': [(2794, '2 234 2345 2345 345 5')], 'wall-both': [(2810, '2 23 23 23')],
    'stub-left': [(2817, '2 0123 0123 012 1')],
    'stub-right': [(2830, '2 234 2345 345 5')], 'stub-both': [(2842, '2 23 23 1')],
    # Mask inserts and the floor under a damaged shop (locations 537–540).
    'brace': [(2848, '0 01245 012345 012345 12345 3')],
    'deck': [(2872, '234 012345 012345 012345 012345 123')],
    'low-deck': [(2902, '234 012345 012345 012345 123')],
    'cinders': [(2926, '045 012345 012345 12345 3')],
    # Also present in both state grids, but not damaged facades.
    'sleepers': [(315, '- 2 1234 34')],
    'posts': [(434, '- 0 0'), (436, '- - 5 5'), (438, '2 23'), (441, '- - - 23 3')],
    'half': [(2533, '- 045 012345 12345')],
}


def renders():
    for name in (*CUTS, 'pile'):
        yield name, name, 0
        if name.startswith('heap'):
            yield name + '-v1', name, 1


def height(name):
    if name.startswith(('heap', 'wall', 'deck')):
        return layout.HEIGHT + 64
    if name.startswith(('stub', 'brace', 'low-deck')):
        return layout.HEIGHT + 32
    return layout.height(name)


def cells(name):
    # Tall facades supply just their bottom five rows. A high party wall,
    # on the other hand, starts at the very top of its own render.
    top = 32 * layout.EXTRA_ROWS.get(name, 0)
    for first, strip in CUTS[name]:
        count = sum(c.isdigit() for c in strip)
        for piece, col, row in layout.strips(strip, *range(first, first+count)):
            yield piece, 32*col, top + 32*row + 16*(1-col%2)
