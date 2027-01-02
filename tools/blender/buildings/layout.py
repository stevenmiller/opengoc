# SPDX-License-Identifier: GPL-3.0-or-later
"""Street modules in screen pixels, shared by Blender and the pack converter."""
from . import surfaces

WIDTH, HEIGHT = 192, 160
FLOOR = 64
SAMPLES = 3

# IDs only. Each row is a strip of our 192 px module; odd columns sit
# half a cell higher. Empty slots do not create or replace records.
SHOP = (
    (1583, None, None, None, 1584, 1585),
    (1586, 1587, 1588, 1589, 1590, 1591),
    (1592, 1593, 1594, 1595, 1596, 1597),
    (1598, 1599, 1600, 1601, 1602, 1603),
    (None, None, None, 1604, None, None),
)
STOREY = (
    (2502, None, None, None, 2503, 2504),
    (2505, 2506, 2507, 2508, 2509, 2510),
    (2511, 2512, 2513, 2514, 2515, 2516),
    (None, 2517, 2518, 2519, None, 2520),
)
ATTIC = (
    (),
    (2521, None, None, None, 2522, 2523),
    (2524, 2525, 2526, 2527, 2528, 2529),
    (None, 2530, 2531, 2532, None, None),
)
ROOF = (
    (2279, 2280, 2281, 2282, 2283, 2284),
    (2285, 2286, 2287, 2288, 2289, 2290),
    (2291, 2292, 2293, 2294, 2295, 2296),
    (None, 2297, 2298, 2299, None, None),
)
MODULES = {'shop': SHOP, 'storey': STOREY, 'attic': ATTIC, 'roof': ROOF}


def strips(columns, *ids):
    """List occupied columns per strip, top to bottom. A dash skips a strip."""
    slots = [(r, int(c)) for r, row in enumerate(columns.split()) for c in row if c != '-']
    if len(slots) != len(ids) or len(set(slots)) != len(ids):
        raise ValueError(f'bad street layout for {ids[0]}')
    return tuple((piece, c, r) for piece, (r, c) in zip(ids, slots))


# A module can supply several sets of IDs. Reuse the same render, including
# its lighting, at every occurrence. Never paint an ID a second time.
MODULES = {name: tuple((piece, c, r) for r, strip in enumerate(rows)
                       for c, piece in enumerate(strip) if piece is not None)
           for name, rows in MODULES.items()}
EXTRA_ROWS = {}


COPIES = {}


def add(name, columns, *ids):
    if name in surfaces.BUILDERS:
        # Every set of street pieces gets its own render (`kerb_s`, `kerb_s-1`, ...): IDs that share a
        # render share its pixels, so one set of IDs would repeat the same stains as the next.
        n = COPIES[name] = COPIES.get(name, -1) + 1
        name = f'{name}-{n}' if n else name
    MODULES[name] = MODULES.get(name, ()) + strips(columns, *ids)


def runs(name, columns, *starts):
    count = sum(c.isdigit() for c in columns)
    for start in starts:
        add(name, columns, *range(start, start + count))


BASE = '045 012345 012345 12345 3'
STEPS = '045 012345 012345 12345 13'
WIDE = '045 012345 012345 012345 13'
UPPER = '045 012345 012345 123'
HALF = '- 045 012345 123'
LOW = '2 01234 012345 123'
HIGH = '234 012345 012345 123'

# Complete the surrounding walls of the stacks sharing the pilot's roof,
# attic and storey. The shopfront is also used as an infill on narrow lots.
runs('shop', BASE, 682, 722, 767, 813, 856, 1070, 1731, 1794, 1877)
runs('shop', '045 012345 012345 012345 3', 906)
runs('shop', STEPS, 959, 1153)
runs('shop', WIDE, 1111)
runs('shop', '045 1245 012345 012345 13', 1015)
add('shop', '0 01245 012345 12345 3', 1830, *range(1848, 1864), 1847)
runs('storey', UPPER, 2139, 2336, 2354, 2372, 2426, 2562, 2649)
runs('attic', HALF, 2390, 2402, 2414)


# Tenement and the roof choices shared across the block.
runs('flats', WIDE, 1515)
add('balcony', UPPER + '5', *range(2667, 2670), 1675, *range(2670, 2676),
    1682, 1683, *range(2676, 2683))
runs('loft', HALF, 2157)
add('tar', LOW, 2169, *range(1386, 1391), 2170, 1392, 1393, 1394, *range(2171, 2176))
runs('tar', '2 03 5 3', 2176)
runs('mansard', HIGH, 2181, 2217, 2300, 2318)
runs('pitched', HIGH, 2199, 2235)
runs('tar', LOW, 2253)
runs('tar', '- 0124 012345 1', 2268)
# The camera cut picks one of three open upper floors and one of three basements for each lot.
CUTS = {'cutaway': (HIGH, 2947), 'cutaway_boards': (HIGH, 2965), 'cutaway_rooms': (HIGH, 2983),
        'cutbase': ('2 01234 012345 12345 3', 3001), 'cutbase_cellar': ('2 01234 012345 12345 3', 3019),
        'cutbase_boiler': ('2 01234 012345 12345 3', 3037)}
for name, (columns, start) in CUTS.items():
    runs(name, columns, start)


runs('depot', STEPS, 1466)
add('mill', UPPER, 2547, 2548, 2549, 1635, *range(2550, 2556), 1642, 1643, *range(2556, 2562))


# Only the street frontage changes; 265 shares the return wall with 264.
runs('cafe', '0 012 012 12 3', 1559)


runs('bank', STEPS, 2036)
runs('office', UPPER, 2444)
runs('penthouse', '01234 012345 012345 123', 2462, 2482)


# A single tall grid. The four omitted cells come from the tenement and
# balcony modules (1518 at grade; 1675, 1682 and 1683 two rows up).
EXTRA_ROWS['rowhouse'] = 5
add('rowhouse', '12 01234 012345 012345 12345 0345 12345 012345 012345 13',
    *range(1616, 1622), 1665, 1666, 1624, 1625, 1626, *range(1667, 1675),
    *range(1676, 1682), *range(1684, 1706))


# The tower only replaces the right end of the penthouse in the normal view.
EXTRA_ROWS.update(tower=3, west=2)
runs('tower', '2 234 2345 2345 345 5', 2609)
runs('west', '0 012 01234 012345 012345 123', 2625)


EXTRA_ROWS['terrace'] = 5
runs('terrace', '- - - - 4 0 12 012 12 3', 1706)


EXTRA_ROWS['hall'] = 4
runs('hall', '4 234 012345 012345 012345 012345 012345 12345 3', 1198)

EXTRA_ROWS['lantern'] = 2
runs('lantern', '2 012345 012345 12345 3', 2120)

EXTRA_ROWS['works'] = 5
add('works', '- 4 045 012345 12345 0345 12345 012345 12345 13',
    1622, 1623, *range(1627, 1635), *range(1636, 1642), *range(1644, 1665))

runs('gate', '01245 012345 012345 12345 3', 2067)

# The same workshop with the walls visible, rather than just the lantern.
runs('lantern', '2 01234 012345 012345 012345 12345 3', 2090)

# Embedded flat roof at +5 rows. The rest of the cap comes from tar.
EXTRA_ROWS['annex'] = 5
add('annex', '2 - 045 012345 012345 012345 012345 012345 12345 3',
    1385, 1391, *range(1395, 1433))

# Same annex raised one more half floor, including the shared cap tip 1385.
EXTRA_ROWS['mezzanine'] = 6
runs('mezzanine', '- - 045 012345 123 - - 01245 012345 12345 3', 1765)

EXTRA_ROWS['spire'] = 5
runs('spire', '23 23 23 23 23 1234 012345 012345 123', 2580)

# Straight kerbs, four returns and their alternate junction pieces. The
# gaps are shared IDs already assigned on a neighbouring straight or bend.
DIAMOND = '- 234 012345 12345 3'
runs('kerb_s', DIAMOND, 1)
runs('kerb_n', DIAMOND, 16)
runs('kerb_w', '- 234 012345 1234', 31)
runs('kerb_e', '- 24 12345 12345 3', 44)
runs('bend_s', '- - 234 1234 3', 57)
runs('bend_n', '- 234 1234 3', 65)
runs('bend_e', '- 4 2345 345', 73)
runs('bend_w', '- 2 0124 1235', 81)
runs('kerb_s', '- 2 01234 1234 3', 90, 222)
runs('kerb_n', '- 234 12345 345', 101)
runs('kerb_w', '- 24 12345 123', 112)
runs('kerb_e', '- 4 234 1234', 122)
runs('bend_s', '- - 24 1234', 130)
runs('bend_n', '- 24 123 3', 136)
runs('bend_e', '- 4 34 34', 142)
runs('bend_w', '- 2 123 123', 147)
# Inside pavement returns at the four projecting quay corners.
runs('inside_s', '- 4 012345 12345 3', 154)
runs('inside_n', '- 234 012345 12345', 167)
runs('inside_e', '- - 234 12345 3', 181)
runs('inside_w', '- - 0234 1234 3', 190)
runs('pavement', DIAMOND, 199)
runs('asphalt', '- - 24 3', 214)
runs('kerb_n', '- 4 234 3', 217)
runs('kerb_w', '- 2 123 13', 233)
runs('kerb_e', '- - 234 234 3', 239)
runs('rail_v', DIAMOND, 246)
runs('rail_u', DIAMOND, 261)
runs('crossing', DIAMOND, 276)
runs('lawn', DIAMOND, 291)
# Isolated patches can occur in several road cells. They have no kerb
# geometry: use one uninterrupted patch of asphalt wherever each recurs.
add('asphalt', '- - 234 3', 306, 307, 309, 308)
add('asphalt', '- - 34 3', 312, 311, 310)
add('asphalt', '- - 1 1', 313, 314)

# Fenced lots, not river tiles. The open parts already come from lawn.
runs('fence_nw', '0123 0123 0123 1', 322)
runs('fence_se', '- 45 2345 2345 3', 335)
runs('fence_ne', '234 2345 345 5', 346)
runs('fence_sw', '- 02 0123 123 3', 357)
runs('fence_w', '0123 0123 0123 123 3', 367)
runs('fence_e', '234 2345 2345 2345 3', 383)
runs('fence_n', '01234 012345 012345 15', 399)
runs('fence_s', '- 0245 012345 12345 3', 418)

# Give the open river (84) first choice of the shared pieces. All four
# straights and the returns use those same strips, even in the flipped view.
add('water', DIAMOND, 445, 446, 447, 492, 493, 494, 451, 452, 453,
    497, 517, 518, 457, 458, 491)
add('quay_sw', '- 0 012 123 3', 444, 448, 449, 450, 454, 455, 456, 459)
runs('quay_ne', '2 234 012345 12345 3', 460)
runs('quay_nw', '2 01234 012345 123', 476)
add('quay_se', '- - 45 2345 3', 495, 496, 498, 499, 500, 501, 502)
runs('point_s', '- - - 23 3', 503)
runs('point_n', '2 234 12345 3', 506)
add('point_e', '- - 5 5', 516, 519)
runs('point_w', '- 0 0', 520)
runs('inlet_s', '- 0 012345 12345 3', 522)
runs('inlet_n', '- 01234 012345 12345 3', 535)
runs('inlet_e', '2 234 12345 2345 3', 552)
runs('inlet_w', '2 1234 0123 123 3', 566)
runs('end_nw', '- 3 23 123', 579)
runs('end_ne', '- 2 234 34', 585)

# The bridge crosses two landings, with a short span between the towers.
runs('span_ne', '2 234 012345 12345', 591)
runs('span_sw', '- 01 012 123 3', 606)
EXTRA_ROWS['pier_n'] = 2
runs('pier_n', '2 23 23 01234 012345 012345 13', 615)
runs('pier_s', '- 23 012345 1234 3', 639)
runs('pier_w', '01 0134 01235 123 3', 652)
runs('pier_e', '245 2345 12345 235', 667)

# Plus-shaped civic hall: the portico version stands on the five middle tiles of the 3x3 lot (bases 250-252, 254-256, 258, 261).
EXTRA_ROWS['civic'] = 6
add('civic', '2 01234 012345 012345 012345 012345 012345 012345 012345 12345 3',
    *range(1312, 1366))

# The same hall without the porticos, on the four corner tiles (bases 281, 284-286, 301-304); six roof pieces at the left edge are shared with the portico hall, which owns them.
EXTRA_ROWS['corner'] = 6
add('corner', '2 0234 12345 2345 0345 012345 012345 012345 012345 12345 3',
    *range(1898, 1946))

# Gothic nave of the two-tile church (base 271).
EXTRA_ROWS['nave'] = 5
add('nave', '- 234 012345 012345 012345 012345 012345 012345 12345 13',
    *range(1752, 1755), 1269, *range(1755, 1759), 1274, 1275, *range(1759, 1763), *range(1280, 1283), 1763, 1764, *range(1285, 1312))

# The nave again with the square tower and spire behind its gable (base 247); the nave pieces stay with the nave.
EXTRA_ROWS['steeple'] = 11
add('steeple', '- 23 23 234 1234 1234 1234 1234 1234 1234 23',
    *range(1246, 1269), *range(1270, 1274), *range(1276, 1280), 1283, 1284)


# The station is three tiles along the line. Flipping exchanges the ends
# (282 and 283); the middle (259) keeps its grid. The platform also owns
# the two deck cells at the far end (1439, 1444). Keep the shared paving.
EXTRA_ROWS.update(station=5, station_hall=5, station_steps=5, viaduct=5, viaduct_span=5)
runs('station', '- 34 2345 12345 12345 345 2345 01235 1235 3', 1433)
runs('station_hall', '- - 2345 012345 012345 012345 012345 02345 2345 3', 1967)
runs('station_steps', '- 234 2345 2345 2345 2345 2345 0235 235 3', 2005)


# The separate elevated line (549/550) meets both ends. Three cells
# of the free span come from the supported span, at the same positions.
runs('viaduct', '- - 234 012345 012345 12345 2345 235 235 3', 3055)
runs('viaduct_span', '- 2 234 0345 01245 123 3', 3086)


# Independent grids have no neighbouring half-cell stencils. Reserve
# complete strips in the unused tail of the 8192-record base bank.
# Keep these separate from MODULES so they never train the shared palette.
def solid_strip(first, rows):
    return tuple((first + 6*r + c, c, r) for r in range(rows) for c in range(6))


SILHOUETTES = {
    'steeple': solid_strip(7600, 10),
    'viaduct': solid_strip(7660, 8),
    'approach': solid_strip(7710, 8),
    'stop': solid_strip(7760, 8),
}


# Alternate whole renders for a tile. Keep these out of MODULES: they
# supply new pack-only records, never a second owner of a location ID.
VARIED = dict.fromkeys(('quay_nw', 'quay_ne', 'quay_sw', 'quay_se', 'lawn'), 8)
# The annex and its raised copy share part of the tar cap. Render their
# embedded cap in step with the separate tar cells to avoid split lights.
ROOFS = ('roof', 'pitched', 'mansard', 'tar', 'annex', 'mezzanine')
VARIED.update(dict.fromkeys(ROOFS, 8))
# Alternate the centre-column road wear as a whole tile. Only one of
# the four choices carries a cover. Isolated asphalt IDs can recur in
# different cells of the same road and must stay cover-free.
ROAD_VARIANTS = ('kerb_w-1', 'bend_w-1', 'inside_n', 'bend_s', 'bend_e')
VARIED.update(dict.fromkeys(ROAD_VARIANTS, 4))
VARIED.update(dict.fromkeys(CUTS, 4))


# The combined row houses borrow cells from the free-standing bases and
# uppers. Every member needs the same number and order of schemes.
FACADES = ('shop', 'storey', 'attic', 'flats', 'balcony', 'loft', 'cafe', 'rowhouse',
           'terrace', 'depot', 'mill', 'works', 'lantern', 'bank', 'office', 'hall')


# The cafe cuts just the front. The bank (also used under commercial
# stacks 297 and 299) has the same STEPS footprint as shops 959 and
# 1153. Clip the same corner independently to each module's own cells.
SHOP_MODULES = ('shop', 'cafe', 'bank')
TRADES = ('bakery', 'grocer', 'diner', 'clothier', 'jewels', 'pawnshop',
          'garage', 'barber', 'drugstore', 'hardware', 'office', 'bank',
          'hotel', 'leisure', 'undertaker', 'laundry', 'general')


def shop_renders(trade):
    from .facades import SCHEMES
    from .styles import STYLES
    for index, style in enumerate(STYLES):
        for scheme in range(len(SCHEMES)):
            yield f'shopfront-{trade}-{style}-{scheme}', 'shop', index*len(SCHEMES) + scheme


def facade_renders():
    from .facades import SCHEMES
    for module in FACADES:
        for variant in range(1, len(SCHEMES)):
            yield f'facade-{module}-{variant}', module, variant


def style_renders():
    from .facades import SCHEMES
    from .styles import STYLES
    # The first eight columns already exist (plain + seven dressings).
    for index, style in enumerate(STYLES[1:], 1):
        for module in FACADES:
            for scheme in range(len(SCHEMES)):
                yield f'style-{style}-{module}-{scheme}', module, index*len(SCHEMES) + scheme


def renders():
    for module in MODULES:
        yield module, module, 0
        for variant in range(1, VARIED.get(module, 1)):
            yield f'{module}-v{variant}', module, variant


# Only the old training atlas defines the shared street inks. These
# swatches replace the changed samples there, never in the piece bank.
def palette_renders():
    for name, module, v in renders():
        if ((module == 'mansard' and v in (0, 2))
                or (module in ('tar', 'annex', 'mezzanine', 'roof') and v == 1)
                or module in ('rowhouse', 'terrace', 'works')):
            yield f'swatch-{name}', module, v


def height(name):
    return HEIGHT + 32 * EXTRA_ROWS.get(name, 0)


def cells(module):
    for piece, col, row in MODULES[module]:
        yield piece, 32 * col, 32 * row + 16 * (1 - col % 2)
