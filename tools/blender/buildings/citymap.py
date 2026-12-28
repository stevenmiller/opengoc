# SPDX-License-Identifier: GPL-3.0-or-later
"""The ground, roofs, plan blocks and map edge of the two overhead views, modelled on the printed pixel grid.

Each piece answers the picture the game asks for at that number: its subject, its layout and its colours.
The models are our own (see docs/art-pack-guide.md): look at the original, never trace or sample it.
Rooftop pieces are 20 pixels square and plan blocks 32; mapkit.py holds the camera, sun and paint recipe.
"""
from random import Random

from buildings import mapkit, overhead_layout as layout

# Screen colours. Several values print as that mixture, one per pixel.
PAINTS = {
    'void': '000000',
    'road': '4d4946 524c4b 4a4742 4f4a4c 55514c 4c4a42 514b49 474540 504b4a 4b4848 53504a 3f484c',
    'worn': '4d4946 453f3a 5b5a4a 3a3733 55504b 4a4540',
    'line': '0b0b0c 14110f 1c1a16 0a0c0e 25221d',
    'flag': '8c8a79 999781 7f7b68 a1a486 8a8a80 a39f87 8a8069 939f7f 9c9488 877d6b a6a08a 7c7a62',
    'joint': '69634f 5b5745 726b57 636047',
    'kerb': 'a89f8c b0a792 9a917c b3aa9b a09a80',
    'shade': '2a2a1a 3b3927 1f1d13 33301f 45422e',
    'soot': '0d0b08 19140d 241d12 070706 2c2717 111410 1c0f08',
    'grass': '4a4618 453f16 504a1b 413b13 464818 4d4316 52501d 3f3812 49481a 4a3e15',
    'fence': 'd48f5b dd9f69 c58350 d89457',
    'rails': '33302d 3b3834 2b2a27',
    'pale': 'cf8b58 5a4c22 d99a62 6f4a22',
    'sea': '1d3448 22394e 1a2c3e 24495b 1f3a50 182636 214256 1c3046',
    'pool': '28503f 2f454a 233f34 385a56 2c384c 215040 41525a 2c5546 2a4440 333f4c 4a5a5e 26483c',
    'bank': 'b7b09c a99d87 c6c0b2 a99379 b3a88f',
    'bank_lit': 'd2cbb8 c8c0a4 ddd6c4 c9c4c0',
    'bank_low': '8c8270 7c725e 948876',
    'dirt': '584f47 4f4740 635950 5b5346',
    # roofs
    'stone': 'b1a68f bdb198 a4977f c7b8a0 aea28e b9a58c 9d9076 c3b59a',
    'stone_low': '67604f 5a5342 726a57 5f584c 6b6350',
    'brown': '8d8069 97896f 82755f a09177 8a7864 927f67',
    'brown_low': '3d3525 483e2c 332c1f 52462f 3f3a28',
    'pitch': '181612 0e0d0c 211d17 14110d',
    'deck': '9e9b93 a9a49b 938f86 aaa79e a19a92',
    'deck_low': '7b776f 85807a 746f66 807c76',
    'cream': 'c9c4b8 d2ccc4 c0bbb0 cfc8b6 d5d1cb',
    'cream_low': 'a19178 a89a82 96876e a59380',
    'white': 'e4e1d3 dcdad2 eeeadc e0dcc4',
    'white_low': 'bfbaa6 c8c4b0 b4b09c',
    'wall': '55514b 4b4842 5f5b54',
    'navy': '1c1658 211a63 170f52',
    'blue': '2d5789 366395 294d7c',
    'aqua': '83dce0 7ad2da',
    'teal': '78c6ac 6fbda3 82cfb6',
    'cobalt': '1a4a9c 2050a6 17418e',
    'slate': '55566f 446270 625f76 3b5866 6a6776 4b6076 3a4c5a 5c526c',
    'slate_low': '13232f 0b151d 1b2f3c 0f1b22 0a0f12 203644',
    'mosaic': '77746f 6e7d90 7a776c 6b87ad 7d7a74 737a80 6f6c64 6c90bd',
    'mosaic_low': '5b564c 4c565c 5f594c 3c5468 544f46 3a3a34 4a5660 2e4666',
    'felt': '7b776f 737a7c 7d7668 77746e', 'mica': '6d92bd 6b88a8 7a9cc4',
    'felt_low': '6b655a 65635a 6f6858', 'mica_low': '4f7c98 587686 4a6c84',
    'plum': '5c5060 4c4252 675868',
    'brick': '9b1d17 8a1812 a8432c a02a1e',
    'scrub': '4a3b1c 3d3517 54401f 433a18 5a3a22 3a3a18 48421c',
    'court': 'a4957c ab9d85 9b8b72 a99a80 a0937d',
    'court_low': '4a2f1c 3a2416 57402a 2c1c12',
    'ruin': '23231a 2e2f22 181a14 38352a 2a3324 101110',
    'corrugated': '1c4fa8', 'corrugated_lit': '6d9ee0', 'corrugated_low': '1b1062',
    # the elevated line
    'tie': 'b5672a c46a22 a95d2a c0763c',
    'tie_low': '6e3210 5c2c10 7c3c14',
    'track': 'b9b6a8 a7a498 c7c4ba',
    'under': '15130f 201c15 0c0c0b 2b271c',
    'girder': '0f100d 1a1c14 26281c 0b0b0a',
    'ballast': '8f8b7a 9d9b88 a4a78e 847f6c',
    # plan only
    'trim': 'b3a18a bcab95 a9967f b7a08a',
    'glass': '6d97ae 7aa3b8 6d9fae',
    'glint': '4fae88 78c2b4 5fb394 86c9bf',
    'gutter': '13232c 0c181f 172c33',
    'gable': 'a39e97 b0aaa3 98948e b6b2ad a2a8b8',
    'gable_low': '3c3734 332f2d 443f3a 2a2827',
    'well': '2f271b 3a3022 281f16 42372a 352a1c 231c14',
    'plaster': 'b9b3a6 c4beb2 aea89b beb6a4 b2aca2 c9c3b6',
    'yard': '9b8458 8d8040 a78c62 8a7a48 a58862',
    'tank': '5aa6dc 6a9ede 4fb4c8 6cb8e2',
    'verd': '93ab9e a9b4ac 7fa08f 9fb2c0 b0aba0 8c9c96',
    'verd_low': '4a5248 32413c 54554a 2b3a42 3f4a40',
    'tie_plan': '3e240c 5c360c 241710 120c08 321208 4a2c10 1c180f 0e0b08',
    # the map edge
    'edge': 'ecdcb4', 'edge_line': '40281a', 'edge_navy': '1c3168',
    # the framed pictures
    'card': 'c4bfc4 c0bbc0 c7c2c6 c4bfc4 c2bdc2 c4bfc4 aabfd6 bdd0ce c6b8c8 c4bfc4',
    'mount': '9c9894', 'mount_low': '595150', 'frame': '050403',
}


def paints():
    made = {name: mapkit.paint(name, colours) for name, colours in PAINTS.items()}
    return made


def fleck(m, ink, x0, y0, x1, y1, chance, rng, z=.3):
    for y in range(y0, y1):
        for x in range(x0, x1):
            if rng.random() < chance:
                m.box(ink, x, y, x+1, y+1, z, .1)


def hip(m, x0, y0, x1, y1, lit, low, rise=6, ridge=None, z=0.0):
    """Four slopes to a ridge ((x, y), (x, y)); the south and east ones lie in their own shade."""
    (a, b), (c, d) = ridge or (((x0+x1)/2, (y0+y1)/2),) * 2
    top = z + rise
    corners = [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]
    m.face(lit, [corners[0], corners[1], (c, d, top), (a, b, top)])
    m.face(low, [corners[1], corners[2], (c, d, top)])
    m.face(low, [corners[2], corners[3], (a, b, top), (c, d, top)])
    m.face(lit, [corners[3], corners[0], (a, b, top)])


# ---------------------------------------------------------------- rooftop ground, 20 pixels

PAVED = {'tl': (0, 0, 10, 10), 'tr': (10, 0, 20, 10), 'bl': (0, 10, 10, 20), 'br': (10, 10, 20, 20)}
# The wall that shades this stretch of pavement.
SHADED = {0: 'l', 2: 't', 14: 'l', 16: 't', 17: 'tl'}


def road(m, size=20):
    m.box('road', 0, 0, size, size, -2, 1)


def pavement(m, n):
    quads = layout.QUADS[n].split()
    road(m)
    for q in quads:
        x0, y0, x1, y1 = PAVED[q]
        m.box('flag', x0, y0, x1, y1, -1, 1, 'joint')
        # Each quarter is one flagstone. The upper course breaks one pixel off the lower.
        if y0 and 't'+q[1] in quads:
            m.box('joint', x0, 10, x1, 11, 0, .05)
        if q[1] == 'r' and q[0]+'l' in quads:
            m.box('joint', 9 if not y0 else 10, y0, 10 if not y0 else 11, y1, 0, .06)
        side, over = q[0] + ('l' if q[1] == 'r' else 'r'), ('t' if y0 else 'b') + q[1]
        if side not in quads:
            edge = (x0, x0+1, x0+1, x0+2) if q[1] == 'r' else (x1-1, x1, x1-2, x1-1)
            m.box('kerb', edge[0], y0, edge[1], y1, 0, .5)
            m.box('joint', edge[2], y0, edge[3], y1, 0, .07)
            if q[1] == 'l':
                m.box('line', 10, y0, 11, y1, -1, .1)
        if over not in quads:
            edge = (y0, y0+1, y0+1, y0+2) if y0 else (y1-1, y1, y1-2, y1-1)
            m.box('kerb', x0, edge[0], x1, edge[1], 0, .45)
            m.box('joint', x0, edge[2], x1, edge[3], 0, .08)
            if not y0:
                m.box('line', x0, 10, x1 + (1 if q == 'tl' and side not in quads else 0), 11, -1, .11)
    for side in SHADED.get(n, ''):
        m.box('shade', 0, 0, *((2, 20) if side == 'l' else (20, 1)), 0, .15 if side == 'l' else .16)


def tramway(m, axes, size=20, first=5):
    road(m, size)
    for axis in axes:
        for k in range(4):
            a = first + 3*k
            m.box('line', *((0, a, size, a+1) if axis == 'x' else (a, 0, a+1, size)), -1, .05 + .01*(axis == 'y'))


def fence(m, edges):
    """Two rails with a dark gap: the outer one solid, the inner one pickets; shade below the north and west."""
    for k, inks in enumerate((('fence', 'pale'), ('rails', 'rails'), ('pale', 'fence'))):
        for j, e in enumerate(edges):
            near = e in 'tl'
            ink, at = inks[0 if near else 1], k if near else 19-k
            # Stop at the matching rail of the adjoining side.
            lo = k if ('l' if e in 'tb' else 't') in edges else 0
            hi = 20-k if ('r' if e in 'tb' else 'b') in edges else 20
            m.box(ink, *((lo, at, hi, at+1) if e in 'tb' else (at, lo, at+1, hi)), 0, 1.2 - .2*(k == 1) + .01*j)
    rng = Random(len(edges)*7 + ord(edges[0]))
    for e in edges:
        if e in 'tl':
            lo = 3 if set(edges) & set('lt' if e == 't' else 't') - {e} else 0
            box = (lo, 3, 20, 5) if e == 't' else (3, lo, 5, 20)
            hi = 17 if ('r' if e == 't' else 'b') in edges else 20
            box = (*box[:2], hi, 5) if e == 't' else (*box[:2], 5, hi)
            fleck(m, 'shade', *box, .75, rng, .1)
            fleck(m, 'line', *((lo, 4, hi, 5) if e == 't' else (4, lo, 5, hi)), .3, rng, .3)


GRASS_EDGES = {25: 't', 26: 'r', 27: 'b', 28: 'l', 29: 'tl', 30: 'tr', 31: 'br', 32: 'bl'}
GRASS_ENDS = {33: 'tl', 34: 'tr', 35: 'br', 36: 'bl'}


def lawn(m, n):
    m.box('grass', 0, 0, 20, 20, -1, 1)
    if n in GRASS_EDGES:
        fence(m, GRASS_EDGES[n])
    elif n in GRASS_ENDS:
        up, left = GRASS_ENDS[n][0] == 't', GRASS_ENDS[n][1] == 'l'
        x, y = 0 if left else 17, 0 if up else 17
        m.box('fence', x, y, x+3, y+3, 0, 1)
        m.box('rails', x + (0 if left else 1), y + (0 if up else 1), x + (2 if left else 3), y + (2 if up else 3), 1, .1)
        m.box('fence', 0 if left else 19, 0 if up else 19, 1 if left else 20, 1 if up else 20, 1, .2)
        if up:
            m.box('line', x + (0 if left else 1), 3, x+3, 4 if left else 5, 0, .1)


def bank(m, e, start=0, end=20):
    """Stone coping, three pixels, lit along its upper or left arris."""
    at = 0 if e in 'tl' else 17
    for ink, a, b, h in (('bank_lit', 0, 1, 1.7), ('bank', 1, 2, 1.6), ('bank_low' if e in 'tl' else 'bank', 2, 3, 1.5)):
        a, b = at+a, at+b
        m.box(ink, *((start, a, end, b) if e in 'tb' else (a, start, b, end)), -1, h)


def sea(m, size=20, ink='sea'):
    m.box(ink, 0, 0, size, size, -2.6, 1)


QUAYS = {37: 'l', 38: 'r', 39: 't', 40: 'b'}
QUAY_ENDS = {41: 'bl', 42: 'br', 43: 'tr', 44: 'tl'}
QUAY_TURNS = {45: 'bl', 46: 'br', 47: 'tr', 48: 'tl'}
CANAL_WALLS = {50: 'r', 51: 'l', 52: 'rt', 53: 'lt', 54: 'rb', 55: 'lb'}


def quay(m, n):
    sea(m)
    if n in QUAYS:
        bank(m, QUAYS[n])
    elif n in QUAY_ENDS:
        x, y = 0 if QUAY_ENDS[n][1] == 'l' else 17, 0 if QUAY_ENDS[n][0] == 't' else 17
        m.box('bank', x, y, x+3, y+3, -3, 3.4)
        m.box('bank_low', x+1, y+1, x+2, y+2, .4, .1)
    elif n in QUAY_TURNS:
        turn(m, QUAY_TURNS[n])
    elif n in CANAL_WALLS:
        walls = CANAL_WALLS[n]
        right = walls[0] == 'r'
        a, b = (17, 20) if right else (0, 3)
        m.box('dirt', a, 0, b, 20, -1, .4)
        if right:
            m.box('line', 17, 0, 18, 20, -.6, .1)
        for ink, x, h in (('bank_lit', 14 if right else 3, 1.8), ('bank', 15 if right else 4, 1.7), ('bank_low', 16 if right else 5, 1.6)):
            m.box(ink, x, 0, x+1, 20, -3, 2+h)
        if len(walls) > 1:
            bank(m, walls[1])
            # The two walls meet on one broad cap stone.
            y = 0 if walls[1] == 't' else 17
            cap = (14, y, 20, y+3) if right else (0, y, 6, y+3)
            m.box('bank', *cap, .7, .2)


def turn(m, corner):
    """A chamfered corner of the basin: coping, joint and a triangle of pavement behind it."""
    def put(points):
        points = [(x if corner[1] == 'l' else 20-x, y if corner[0] == 'b' else 20-y) for x, y in points]
        return points if (corner[1] == 'l') == (corner[0] == 'b') else points[::-1]
    for ink, d, h in (('bank_lit', 0, 1.8), ('bank', 1, 1.85), ('bank_low', 2.4, 1.9), ('flag', 3.4, 1.95)):
        near = max(0, 3-d)
        top = 5 + .59*d if near else 5 + 1.41*d - (3-0)
        if near:
            m.poly(ink, put([(0, 0), (near, 0), (near, top), (15-.59*d, 17+min(d, 3)), (20, 17+min(d, 3)), (20, 20), (0, 20)]), -3, h+1)
        else:
            m.poly(ink, put([(0, top), (20-top, 20), (0, 20)]), -3, h+1)


def ground(m, n):
    if n in layout.QUADS:
        pavement(m, n)
    elif n in (19, 24):
        road(m)
    elif n in (20, 21, 22):
        tramway(m, {20: 'x', 21: 'y', 22: 'xy'}[n])
    elif n == 23 or n in layout.LAWNS:
        lawn(m, n)
    elif n == 49:
        sea(m)
    elif n == 56:
        dormered(m, 'stone', 'stone_low')
    else:
        quay(m, n)


# ---------------------------------------------------------------- roofs, 20 pixels

def block(m, ink='wall', right='pitch'):
    """The dark well between neighbours: every roof stands a little inside it."""
    m.box(ink, 0, 0, 20, 20, -6, 1)
    m.box(right, 17, 0, 20, 20, -5, .2)


def dormered(m, lit, low):
    """A broad slope over a row of dormers facing south; only its east end falls away into the dark."""
    block(m, 'well')
    m.face(lit, [(0, 0, 0), (20, 0, 0), (14, 11, 1), (0, 11, 1)])
    m.face(lit, [(0, 11, 1), (5, 11, 1), (1, 20, .2), (0, 20, .2)])
    m.face('brown_low', [(20, 0, -.1), (20, 20, -.1), (17, 20, -.1), (14, 10, -.1)])
    m.face('well', [(5, 10, .9), (15, 10, .9), (19, 20, .9), (1, 20, .9)])
    m.face(low, [(6, 11, 1.1), (14, 11, 1.1), (17.6, 20, 1.1), (2.4, 20, 1.1)])
    # Each dormer: a small lit head and cheek over a dark light, and its shade down the slope.
    pale = 'bank_lit' if lit == 'stone' else 'stone'
    head = 'stone' if lit == 'stone' else 'brown'
    for x in (5, 9, 13):
        m.box(head, x, 13, x+2, 14, 1.1, .4)
        m.box('brown' if lit == 'stone' else low, x, 14, x+1, 16, 1.1, .3)
        m.box('wall', x+1, 14, x+2, 16, 1.1, .3)
        m.box('brown_low', x+1, 16, x+3, 17, 1.1, .1)
    # Lead along the break of the slope, and a few slipped slates above it.
    m.box(pale if lit == 'stone' else head, 6, 10, 14, 11, 1, .3)
    rng = Random(66 if lit == 'stone' else 79)
    fleck(m, low, 1, 2, 14, 9, .10, rng, 1)
    fleck(m, pale, 1, 2, 14, 9, .08, rng, 1.05)


def ridged(m, n):
    """57: a long ridge west to east, broken in the middle by a party wall, with a stack on either side."""
    m.box('stone_low', 0, 0, 20, 20, -9, 1)
    fleck(m, 'brown', 0, 11, 20, 20, .3, Random(57), 1.2)
    fleck(m, 'brown', 0, 2, 20, 9, .25, Random(58), 1.2)
    m.face('stone', [(0, 0, -6), (20, 0, -6), (20, 10, 1), (0, 10, 1)])
    m.face('brown', [(0, 10, 1), (20, 10, 1), (20, 20, -2), (0, 20, -2)])
    m.box('stone_low', 0, 13, 20, 20, -2, 3)
    # The ridge itself reads as one line: lit on top, dark just below.
    m.box('bank_lit', 0, 9, 20, 10, 1, .5)
    m.box('brown_low', 0, 10, 20, 11, 1, .5)
    m.box('bank_lit', 0, 1, 20, 2, -5.4, .4)
    m.box('stone_low', 0, 0, 20, 1, -5, .8)
    m.box('brown', 9, 2, 11, 3, -3, 3)
    m.box('wall', 10, 3, 12, 6, -3, 2)
    # The break: a coped party wall down both slopes.
    m.box('bank_lit', 9, 7, 11, 12, 1, 1)
    m.box('brown_low', 11, 8, 12, 14, 1, .8)
    fleck(m, 'brown', 0, 13, 20, 19, .3, Random(59), 1)
    m.box('bank_lit', 8, 15, 9, 18, 1, .6)
    m.box('stone', 9, 15, 10, 18, 1, .5)


def pyramid(m, n):
    """58: a steep pointed roof; its far side is black."""
    m.box('pitch', 0, 0, 20, 20, -9, 1)
    m.box('scrub', 0, 0, 20, 1, 0, 1)
    m.box('stone', 0, 1, 20, 11, -4, 1)
    m.box('stone_low', 0, 11, 7, 20, -4, 1)
    hip(m, 3, 3, 18, 20, 'stone', 'pitch', 14, ((14, 8), (15, 8)), -3)
    m.box('bank_lit', 4, 4, 5, 5, 0, 1)
    m.box('cream', 17, 3, 18, 4, 0, 1)


def studio_roof(m, n):
    """59, 60, 80: stepped flats over a long window band. 70 and 81 turn the building round."""
    dim = n in (80, 81)
    wall, roof, top, trim = ('brown', 'deck_low', 'cream_low', 'cream') if dim else ('white_low', 'deck', 'cream', 'white')
    m.box('stone', 0, 0, 20, 20, -7, 1)
    m.box('wall', 17, 1, 20, 20, -6, .1)
    south = n not in (70, 81)
    def band(y0, y1):
        """The steps count away from the street front."""
        return (y0, y1) if south else (20-y1, 20-y0)
    def slab(ink, x0, y0, x1, y1, z, h):
        a, b = band(y0, y1)
        m.box(ink, x0, a, x1, b, z, h)
    slab(wall, 1, 0, 19, 14, -6, 2)
    slab(roof, 2, 2, 18, 7, -4, .4)
    slab(trim, 1, 7, 18, 8, -4, 1.4)
    slab(top, 2, 8, 18, 12, -4, 1.2)
    slab('deck_low', 2, 12, 18, 13, -4, .8)
    slab(trim, 18, 2, 19, 6, -4, 1.2)
    m.box(trim, 0, 5, 1, 17, -5, 1)
    # The windows always read downwards from their lit heads.
    y = 13 if south else 2
    m.box('wall', 1, y+4, 19, y+6, -5, .2)
    for x in (2, 10):
        m.box('blue', x, y, x+7, y+1, -5, 1.5)
        m.box('navy', x, y+1, x+7, y+5, -5, 1.4)
        for k in range(3):
            m.box('aqua', x+1+2*k, y+1, x+2+2*k, y+2, -4, .6)
            m.box('plum', x+1+2*k, y+2, x+2+2*k, y+3, -4, .5)
        # A narrow glint along the sill of the long window.
        m.box('blue', x, y+4, x+7, y+5, -5, 1.45)
        m.box('teal', x+4, y+4, x+6, y+5, -5, 1.5)


def slates(m, n):
    """62: a slate pitch with its ridge north to south."""
    m.box('slate_low', 0, 0, 20, 20, -9, 1)
    m.face('slate', [(0, 0, -3), (9, 0, 2), (9, 20, 2), (0, 20, -3)])
    m.face('slate_low', [(9, 0, 2), (20, 0, -4), (20, 20, -4), (9, 20, 2)])


def stoop(m, n):
    """63: a pale slope over a face in full shadow."""
    m.box('pitch', 0, 0, 20, 20, -9, 1)
    m.box('scrub', 0, 0, 20, 1, 0, 1)
    m.face('stone', [(0, 1, -4), (20, 1, -4), (20, 10, 1), (0, 10, 1)])
    m.face('brown_low', [(0, 10, 1), (20, 10, 1), (20, 20, -10), (0, 20, -10)])
    fleck(m, 'bank_lit', 1, 2, 19, 9, .14, Random(63), 0)
    fleck(m, 'brown', 1, 1, 19, 9, .25, Random(64), 0)
    m.box('soot', 0, 10, 20, 11, 0, 1.2)


def allotment(m, n):
    """67: overgrown ground between two light walls."""
    m.box('scrub', 0, 0, 20, 20, -2, 1)
    m.box('cream', 18, 0, 19, 19, -1, .8)
    m.box('cream_low', 0, 0, 1, 20, -1, .6)
    m.box('brown', 0, 19, 20, 20, -1, .7)
    fleck(m, 'court_low', 2, 1, 17, 18, .3, Random(7), -1)


def flagged(m, n):
    m.box('flag', 0, 0, 20, 20, -2, 1)
    for at in (0, 10, 19):
        m.box('joint', 0, at, 20, at+1, -1, .05)
        m.box('joint', at, 0, at+1, 20, -1, .06)


def courtyard(m, n):
    """69: a tan court sunk among the backs of the houses."""
    m.box('court', 0, 0, 20, 20, -8, 1)
    m.box('court_low', 0, 0, 20, 2, -7, 4)
    m.poly('court_low', [(0, 2), (4, 2), (3, 6), (1, 12), (2, 20), (0, 20)], -7, 3)
    m.box('court_low', 4, 2, 9, 4, -7, 2)
    m.box('soot', 6, 16, 12, 20, -7, 1)
    m.box('court_low', 5, 17, 13, 20, -7, .6)


def vaulted(m, n):
    """71, 82: a flat with a barrel vault at the east; 72 and 83 have it at the west."""
    east, dark = n in (71, 82), n in (82, 83)
    lit, low, deck = ('brown', 'court_low', 'deck_low') if dark else ('stone', 'stone_low', 'deck')
    block(m)
    m.box(deck, 1, 1, 18, 18, -5, 2)
    m.box('white_low' if not dark else 'cream_low', 0, 0, 19, 1, -5, 2.6)
    x = 11 if east else 2
    from math import cos, pi, sin
    m.grid(lambda r, c: lit if c < 5 else low, [[(x + 3.5 - 3.5*cos(pi*c/8), y, -3 + 3.5*sin(pi*c/8)) for c in range(9)] for y in (2, 18)])
    m.box('wall', 1, 1, 18, 2, -3, .1)
    trim = 'cream' if dark else 'white'
    if east:
        m.poly(trim, [(2, 9), (3, 9), (3, 15), (6, 15), (6, 17), (2, 17)], -3, 1.4)
        m.box('pitch', 4, 10, 6, 15, -3, .1)
    else:
        m.box('pitch', 9, 2, 11, 16, -3, .1)
        m.poly(trim, [(14, 3), (18, 3), (18, 11), (17, 11), (17, 4), (14, 4)], -3, 1.4)
        m.box('pitch', 14, 5, 16, 7, -3, .1)
    m.box('wall', 1, 18, 19, 19, -5, 2)


def mosaic(m, n):
    """73, 84: mineral felt behind a low parapet, a lantern in the corner; 77 adds a rayed skylight."""
    dark = n == 84
    block(m)
    m.box('felt_low' if dark else 'felt', 1, 1, 19, 19, -5, 2)
    # Every other pixel of the mineral felt is slate blue.
    rng = Random(n)
    for y in range(2, 18):
        for x in range(2, 18):
            if (x + y) % 2 and rng.random() < .62:
                m.box('mica_low' if dark else 'mica', x, y, x+1, y+1, -3, .02)
    m.box('pitch', 1, 1, 18, 2, -3, .1)
    m.box('pitch', 1, 2, 2, 18, -3, .11)
    m.box('white_low', 0, 0, 18, 1, -5, 3)
    trim = 'white_low' if dark else 'white'
    m.box(trim, 2, 18, 15, 19, -3, .5)
    m.box(trim, 18, 6, 19, 12, -3, .5)
    if n == 77:
        rays(m)
        return
    m.box('white', 2, 2, 7, 7, -3, 1.2)
    m.box('white', 3, 3, 6, 6, -1.8, .6)
    m.box('plum', 15, 13, 19, 18, -3, .4)
    m.box('plum', 14, 15, 15, 18, -3, .3)


def rays(m):
    from math import cos, pi, sin
    for k in range(8):
        a = pi*k/4
        ink = 'white' if k == 5 else 'cream' if k in (4, 6) else 'cream_low' if k in (3, 7) else 'pitch'
        x, y = 10 + 7*cos(a), 10 + 7*sin(a)
        u, v = -.5*sin(a), .5*cos(a)
        m.poly(ink, [(10-u, 10-v), (x-u, y-v), (x+u, y+v), (10+u, 10+v)], -3, .1 + .01*k)


def brickwork(m, n):
    """74, 86: a red brick shell with stepped stone quoins round a hipped roof."""
    dark = n == 86
    m.box('brick', 0, 0, 20, 20, -7, 2)
    m.box('court_low', 2, 19, 20, 20, -5, .1)
    m.box('pitch', 19, 4, 20, 20, -5, .2)
    lit, low = ('brown', 'brown_low') if dark else ('stone', 'stone_low')
    m.box(low, 2, 2, 18, 18, -5, .5)
    m.poly(lit, [(2, 2), (18, 2), (12, 8), (7, 13), (2, 18)], -5, .8)
    m.poly('bank_lit' if not dark else lit, [(6, 11), (13, 3), (15, 3), (8, 11), (5, 15)], -5, .85)
    for y in (5, 13):
        for x in (0, 17):
            m.box('cream_low' if dark else 'cream', x, y, x+3, y+2, -5, 1.6)
            m.box(low, x, y+2, x+3, y+3, -5, 1)


def whitewashed(m, n):
    """75, 85: a white flat with a lantern, a hatch and one glazed lean-to."""
    dim = n == 85
    block(m)
    m.box('cream_low' if dim else 'cream', 1, 1, 19, 18, -5, 2)
    trim = 'cream' if dim else 'white'
    m.box(trim, 0, 0, 19, 1, -5, 2.6)
    m.box(trim, 18, 1, 19, 18, -5, 2.6)
    m.box(trim, 0, 1, 1, 18, -5, 2.5)
    m.box('white', 2, 2, 7, 7, -3, 1.4)
    m.box('white', 3, 3, 6, 6, -1.6, .6)
    m.box('white', 15, 2, 17, 5, -3, 1.2)
    m.box('wall', 17, 4, 18, 6, -3, .1)
    m.box('blue', 2, 12, 8, 13, -3, 1.3)
    m.box('aqua', 2, 13, 8, 15, -3, 1.2)
    fleck(m, 'teal', 2, 13, 8, 15, .4, Random(n), -1.8)
    m.box('cobalt', 2, 15, 8, 16, -3, 1.1)
    m.box('navy', 2, 16, 8, 17, -3, 1.0)


def corrugated(m, x1=20):
    """Sheet iron in hard vertical stripes, a four pixel wave."""
    m.box('corrugated_low', 0, 0, x1, 20, -6, 1)
    for x in range(0, x1, 4):
        m.box('corrugated_lit', x + (x//4) % 2, 0, x+1 + (x//4) % 2, 20, -5, 1)
        m.box('corrugated', x + 1 - (x//4) % 2 * 1, 0, x+2 - (x//4) % 2, 20, -5, .9)
        m.box('corrugated_low', x+2, 0, x+4, 20, -5, .8)


def works_roof(m, n):
    corrugated(m, 13 if n == 78 else 20)
    if n == 78:   # the end bay: three round vents on a white ledge
        m.box('white', 13, 0, 16, 20, -5, 1.6)
        m.box('deck_low', 16, 0, 19, 20, -5, 1)
        m.box('wall', 19, 0, 20, 20, -6, .2)
        for y in (2, 8, 15):
            m.disc('deck', 16.5, y+1.5, 2, -4, 1.2, 12)
            m.box('pitch', 15, y+1, 18, y+3, -2.8, .1)
            m.box('pitch', 16, y, 17, y+4, -2.8, .12)


def wreck(m, n):
    """87: charred timbers and rubble."""
    rng = Random(87)
    m.box('ruin', 0, 0, 20, 20, -7, 1)
    for k in range(9):
        x, y = rng.randrange(1, 14), rng.randrange(1, 18)
        m.box('pitch' if k % 2 else 'ruin', x, y, x + rng.randrange(3, 7), y+1, -6, 1 + k % 3)
    m.box('pitch', 3, 2, 4, 11, -6, 2)
    m.box('pitch', 18, 6, 20, 19, -6, .3)


def elevated(m, n):
    """The raised line: ties on two rails between lattice girders. Where the gaps are open the street shows."""
    if n != 88:
        m.box('under', 0, 0, 20, 20, -5, 1)
        m.box('ballast', 5, 0, 15, 20, -4.5, .6)
        fleck(m, 'under', 5, 0, 15, 20, .3, Random(n), -3.9)
    for x in (0, 16):
        m.box('girder', x, 0, x+4, 20, -4, 1)
        for y in range(20):
            if y % 4 != 3:
                m.box('track' if y % 4 == 1 else 'ballast' if y % 4 == 2 else 'under', x + (1 + (y//2) % 2 if x else 2 - (y//2) % 2), y, x + (2 + (y//2) % 2 if x else 3 - (y//2) % 2), y+1, -3, .2)
    for y in range(1, 20, 4):
        m.box('tie', 5, y, 15, y+1, -4, 1.4)
        m.box('tie_low', 9, y+1, 15, y+2, -4, 1.3)
        for x in (3, 15):
            m.box('girder', x, y, x+2, y+2, -4, 2)
        # The dark mouth between alternate ties.
        m.box('pitch', 7, y+3, 8, y+4, -3, .1)
        m.box('pitch', 12, y+2, 13, y+4, -3, .1)
        if y % 8 == 5:
            m.box('pitch', 7, y+2, 12, y+4, -3, .11)
    for x in (6, 13):
        for y in range(3, 20, 4):
            m.box('track', x, y, x+1, y+1, -2, .3)


ROOFS = {
    57: ridged, 58: pyramid, 59: studio_roof, 60: studio_roof, 61: elevated, 62: slates, 63: stoop, 64: elevated,
    65: elevated, 66: lambda m, n: dormered(m, 'stone', 'stone_low'), 67: allotment, 68: flagged, 69: courtyard,
    70: studio_roof, 71: vaulted, 72: vaulted, 73: mosaic, 74: brickwork, 75: whitewashed, 76: works_roof, 77: mosaic,
    78: works_roof, 79: lambda m, n: dormered(m, 'brown', 'brown_low'), 80: studio_roof, 81: studio_roof, 82: vaulted,
    83: vaulted, 84: mosaic, 85: whitewashed, 86: brickwork, 87: wreck, 88: elevated,
}


def roof_piece(m, n):
    ROOFS.get(n, ground)(m, n)


# ---------------------------------------------------------------- the map edge

FACING = {0: 'r', 1: 'l', 2: 'b', 3: 't', 4: 'br', 5: 'bl', 6: 'tr', 7: 'tl'}


def edge(m, n, size):
    """A surveyor's neat line: a cream margin, a fine rule, then a scale bar of navy and cream lengths."""
    m.box('void', 0, 0, size, size, -1, .5)
    sides = FACING[n]
    wide = 8
    # From the map outwards: rule, scale bar, rule, margin.
    bands = [('edge', 0, wide), ('edge_line', 0, 1), ('edge_navy', 1, 4), ('edge_line', 4, 5)]

    def strip(side, ink, a, b, lo, hi, z):
        m.box(ink, *{'l': (a, lo, b, hi), 'r': (size-b, lo, size-a, hi), 't': (lo, a, hi, b), 'b': (lo, size-b, hi, size-a)}[side], 0, z)

    if len(sides) == 1:
        for k, (ink, a, b) in enumerate(bands):
            strip(sides, ink, a, b, 0, size, .1 + .01*k)
        length = size//4
        for i in (1, 3):
            strip(sides, 'edge', 1, 4, i*length, (i+1)*length, .2)
        return
    # A corner is a set of squares round the map's own corner, with a cream stud in the bar.
    x = 0 if sides[1] == 'l' else size
    y = 0 if sides[0] == 't' else size
    dx, dy = (1 if x == 0 else -1), (1 if y == 0 else -1)
    for k, r in enumerate((wide, 5, 4, 1)):
        ink = ('edge', 'edge_line', 'edge_navy', 'edge_line')[k]
        m.box(ink, min(x, x+dx*r), min(y, y+dy*r), max(x, x+dx*r), max(y, y+dy*r), 0, .1 + .01*k)
    m.box('edge', min(x+dx*2, x+dx*3), min(y+dy*2, y+dy*3), max(x+dx*2, x+dx*3), max(y+dy*2, y+dy*3), 0, .2)


# ---------------------------------------------------------------- plan blocks, 32 pixels

def lot(m, soot=True, trim=True):
    """The kerb round a built block: lit along the north and west, a deep shadow to the south and east."""
    road(m, 32)
    if soot:
        m.box('soot', 29, 5, 32, 32, -1, .1)
        m.box('soot', 4, 29, 32, 32, -1, .11)
    if trim:
        m.box('trim', 2, 2, 29, 3, -1, 1.2)
        m.box('trim', 2, 3, 3, 29, -1, 1.2)


PLOTS = (3, 12, 21)


def fittings(m, x, y, w, rng, count, pale='bank_lit', dim='stone_low'):
    """Vents, hatches and ledges of one or two pixels, each with its own shade: no two roofs alike."""
    spots = [(i, j) for i in range(1, w-1) for j in range(1, 6)]
    for i, j in rng.sample(spots, count):
        wide = min(rng.choice((1, 1, 2)), w-1-i)
        m.box(pale, x+i, y+j, x+i+wide, y+j+1, .7, .3)
        m.box(dim, x+i, y+j+1, x+i+wide, y+j+2, .7, .2)


def little(m, kind, x, y, rng, dark=False, w=8):
    """One house of a plan block, eight pixels square: the rooftop pieces boiled down.

    Houses of one block stay close in value, but a dark quarter must stay clearly darker than a pale one:
    that is how the districts read on the whole plan. The interest is in small things: a ledge, a vent, a lit pane."""
    def at(ink, x0, y0, x1, y1, h=1.0, z=-1):
        m.box(ink, x+x0, y+y0, x+min(w, x1), y+y1, z, h)
    lit, low = ('brown', 'brown_low') if dark else ('stone', 'stone_low')
    if kind in ('hip', 'red'):
        at(low, 0, 0, w, 8, .8)
        fleck(m, 'brown' if not dark else 'stone_low', x+3, y+3, x+w, y+8, .62 if not dark else .08, rng, -.2)
        if dark:
            fleck(m, 'well', x+4, y+4, x+w, y+8, .4, rng, -.15)
        edge = [(x+w, y), (x+w-3, y+3), (x+3, y+6), (x, y+8)] if not dark else [(x+w-1, y), (x+w-4, y+3), (x+2, y+5), (x, y+7)]
        m.poly(lit, [(x, y), *edge], -1, 1)
        fleck(m, 'bank_lit' if not dark else 'stone', x+1, y+1, x+5, y+4, .35, rng, 0)
        fleck(m, 'brown' if not dark else low, x, y+1, x+4, y+6, .12, rng, .1)
        # A row of dormer cheeks along the shaded foot.
        k = rng.randrange(2)
        for i in range(2+k, w-1, 3):
            at('brown' if not dark else 'stone_low', i, 5, i+1, 6, 1.2)
        if kind == 'red':
            for k in (0, 2, 3, 6):
                at('brick', 0, k, 1, k+1, 1.6)
            at('brick', 0, 7, w, 8, 1.2)
            at('fence', 2, 0, 6, 1, 1.3) if not dark else at('brick', 0, 0, w, 1, 1.3)
    elif kind == 'white':
        at('cream' if not dark else 'deck', 0, 0, w, 8, 1.4)
        fleck(m, 'plaster' if not dark else 'deck_low', x, y+2, x+w, y+7, .3 if not dark else .55, rng, .45)
        fleck(m, 'white_low' if not dark else 'stone_low', x, y+2, x+w, y+7, .14, rng, .5)
        at('white' if not dark else 'cream', 1, 1, 3, 2, 1.8)
        at('wall', 4, 0, 5, 2, 1.5)
        at('aqua' if not dark else 'teal', w-3, 1, w-1, 2, 1.7)
        at('cobalt' if not dark else 'navy', w-3, 2, w, 3, 1.6)
        fittings(m, x, y+1, w, rng, 2)
        at('stone_low', 0, 7, w, 8, .4)
    elif kind == 'band':
        at('deck' if not dark else 'brown', 0, 0, w, 5, 1.3)
        fleck(m, 'deck_low' if not dark else 'stone', x, y, x+w, y+3, .3, rng, .35)
        fittings(m, x, y-1, w, rng, 1)
        at('cream', 0, 4, w, 5, 1.5)
        at('navy', 1, 5, w-1, 7 if dark else 6, 1.1)
        # A few panes in the long window catch the light.
        for i in rng.sample(range(1, w-1), 2):
            at('blue', i, 5, i+1, 6, 1.2)
        at('white_low', 0, 2, 1, 7, 1.4)
        at(low, 1, 6, w, 7, .9)
        if not dark:
            fleck(m, lit, x+1, y+6, x+w, y+7, .35, rng, 0)
        at('well', 0, 7, w, 8, .3)
    elif kind == 'mosaic':
        at('mosaic' if not dark else 'mosaic_low', 0, 0, w, 8, 1.3)
        at('white_low', 0, 0, 1, 2, 1.7)
        at('deck', 1, 0, w-3, 1, 1.6)
        at('plum', w-2, 5, w, 8, 1.4)
        fleck(m, 'blue', x+1, y+2, x+w, y+7, .15, rng, .5)
        fleck(m, lit, x, y+1, x+w-2, y+8, .22 if not dark else .12, rng, .55)
        fittings(m, x, y, w, rng, 2, 'white_low')
    else:   # a vault beside a flat
        at('deck', 0, 0, w, 7, 1.3)
        at(lit, 5, 0, w, 7, 1.7)
        fleck(m, 'brown' if not dark else low, x+5, y+3, x+w, y+7, .25, rng, .75)
        at('white_low', 0, 3, 1, 6, 1.7)
        at('well', 1, 4, 2, 6, 1.4)
        at('white', 0, 5, 2, 7, 1.7)
        at('well', 1, 4, 2, 5, 1.75)
        fittings(m, x, y-1, 5, rng, 1)
        at('stone_low', 0, 7, w, 8, .4)


# Three rows of three, west to east; the middle one is the court.
BLOCKS = {
    1: 'mosaic band mosaic / band court band / mosaic band mosaic',
    2: 'hip mosaic hip / mosaic red mosaic / hip mosaic hip',
    3: 'hip white hip / white court white / hip white hip',
    15: 'white vault band / red court white / hip vault hip',
    16: 'white vault hip / vault court hip / hip vault red',
    17: 'red white white / hip court vault / band white hip',
    18: 'band hip red / vault court vault / band white red',
}


def houses(m, n, take=0):
    rng, dark = Random(n + 31*take), n < 10
    lot(m)
    m.box('well' if dark else 'stone_low', 3, 3, 29, 29, -1, .2)
    for y, row in zip(PLOTS, BLOCKS[n].split('/')):
        for x, kind in zip(PLOTS, row.split()):
            if kind == 'court':
                # Barely below the roofs, or their shadows close into one black lane across the block.
                m.box('court_low' if dark else 'stone_low', x-1, y-1, x+9, y+1, -.3, .1)
                m.box('court_low' if dark else 'stone_low', x-1, y, x+1, y+7, -.3, .12)
                m.box('court', x+1, y+1, x+8, y+8, -.3, .2)
                fleck(m, 'court_low', x+1, y+1, x+8, y+8, .12, rng, -.1)
                m.box('brown_low', x+3, y+6, x+5, y+8, -.1, .2)
            else:
                little(m, kind, x, y, rng, dark)


def stripes(m, x0, y0, x1, y1):
    """Glazed works: a lit pane, a green glint, then two of gutter, repeated."""
    m.box('gutter', x0, y0, x1, y1, -1, .8)
    for x in range(x0, x1, 4):
        m.box('glass', x, y0, x+1, y1, -1, 1.8)
        if x+1 < x1:
            m.box('glint', x+1, y0, x+2, y1, -1, 1.7)
        if x+2 < x1:
            m.box('pitch', x+2, y0, x+3, y1, -1, .9)


def terrace(m, x, y0=3, y1=29, lit=5):
    """A long pale gable, its east slope in shade."""
    m.box('gable', x, y0, x+lit, y1, -1, 1.6)
    m.box('gable_low', x+lit, y0, x+lit+3, y1, -1, 1)
    m.box('pitch', x+lit, y0 + 1, x+lit+1, y1, 0, .1)
    m.box('stone_low', x+lit+3, y0, x+lit+4, y1, -1, .9)


def storage(m, x, y, w, h, seed):
    m.box('yard', x, y, x+w, y+h, -1, .8)
    m.box('brown_low', x, y, x+w, y+1, -.2, .1)
    fleck(m, 'brown', x, y+1, x+w, y+h, .2, Random(seed), -.2)


def works(m, n):
    lot(m)
    if n == 8:
        stripes(m, 3, 3, 12, 29)
        stripes(m, 11, 19, 29, 29)
        m.box('deck_low', 12, 3, 29, 19, -1, .4)
        from math import cos, pi, sin
        def octagon(r):
            return [(20.5 + r*cos(pi*(k+.5)/4), 11 + r*sin(pi*(k+.5)/4)) for k in range(8)]
        m.poly('soot', [(x+1.2, y+1.2) for x, y in octagon(8.5)], -.6, .1)
        m.poly('gutter', octagon(8.2), -.6, 1.4)
        m.poly('tank', octagon(7.2), .8, .3)
    elif n == 10:
        for x in (3, 12, 21):
            terrace(m, x)
    elif n == 11:
        stripes(m, 3, 3, 21, 29)
        terrace(m, 22, lit=4)
    elif n == 12:
        stripes(m, 3, 3, 29, 12)
        storage(m, 3, 13, 26, 6, 12)
        stripes(m, 3, 19, 29, 29)
    elif n == 13:
        stripes(m, 3, 3, 15, 29)
        storage(m, 15, 3, 5, 9, 13)
        storage(m, 15, 12, 5, 16, 14)
        terrace(m, 20, lit=4)
    else:
        stripes(m, 3, 3, 29, 29)


# The kerb of a green lies two pixels in from the tile on these sides; the rest runs on into the next tile.
GREENS = {25: 'l', 26: '', 27: 'tr', 28: 'tl', 29: 'b', 30: 'br', 31: 'bl', 32: 'r', 33: 't',
          62: 'tbl', 63: 'tbr', 64: 'tlr', 65: 'lrb', 66: 'tb', 67: 'lr',
          5: 'tblr', 68: 'lrb', 69: 'tlr', 70: 'tbr'}


def green(m, edges):
    road(m, 32)
    x0, x1 = 2 if 'l' in edges else 0, 30 if 'r' in edges else 32
    y0, y1 = 2 if 't' in edges else 0, 30 if 'b' in edges else 32
    m.box('trim' if edges else 'grass', x0, y0, x1, y1, -1, .5)
    m.box('grass', x0 + ('l' in edges), y0 + ('t' in edges), x1 - ('r' in edges), y1 - ('b' in edges), -.5, .1)


def chapel(m, n):
    """A copper-roofed church lying across the green, its tower throwing a long shadow."""
    green(m, GREENS[n])
    m.poly('pitch', [(3, 22), (22, 21), (28, 26), (32, 29), (32, 12), (29, 11), (29, 22)], -.4, .1)
    m.box('verd', 3, 11, 26, 16, -.4, 3)
    m.box('verd_low', 3, 16, 26, 21, -.4, 2.6)
    for x in range(4, 26, 4):
        m.box('verd_low', x, 11, x+1, 14, 2.6, .2)
        m.box('glint', x+2, 11, x+3, 13, 2.6, .2)
    m.box('verd', 21, 11, 29, 16, -.4, 3.4)
    m.box('glint', 24, 11, 29, 12, 3, .2)
    m.poly('pitch', [(23, 20), (26, 14), (28, 13), (28, 21)], 3, .2)
    m.box('verd', 28, 12, 29, 16, 3, .3)


def homestead(m, n):
    """0: six fenced gardens either side of a terrace."""
    road(m, 32)
    m.box('trim', 2, 2, 30, 30, -1, .5)
    for y in (4, 13, 22):
        for x0, x1 in ((3, 11), (21, 29)):
            m.box('grass', x0, y - (y == 4), x1, y+8, -.5, .1)
    m.box('white_low', 11, 2, 16, 30, -.5, 2)
    fleck(m, 'gable', 11, 3, 16, 29, .5, Random(4), 1.5)
    m.box('gable_low', 16, 3, 21, 30, -.5, 1.3)
    m.box('pitch', 21, 3, 23, 30, -.4, .1)
    fleck(m, 'soot', 23, 3, 25, 30, .5, Random(5), -.3)
    m.box('soot', 14, 30, 25, 32, -1, .2)


def raised(m, shade=True, rows=(0, 32)):
    """The elevated line across a plan block, with its shadow lying in slats to the east."""
    a, b = rows
    if shade:
        for y in range(a, b):
            for x in range(21, 26):
                if (x + y) % 2 or (x + 2*y) % 5 == 0:
                    m.box('pitch', x, y, x+1, y+1, -.2 if y < 32 else 0, .12)
    m.box('under', 11, 0, 21, 32, 1, 1)
    m.box('tie_plan', 14, 0, 18, 32, 2, .1)
    for y in range(1, 32, 4):
        m.box('tie_low', 15, y, 17, y+1, 2, .2)
    for x in (11, 13, 18, 20):
        m.box('track' if x in (13, 18) else 'ballast', x, 0, x+1, 32, 2, .4)
    m.box('gutter', 12, 0, 13, 32, 2, .15)


ALONG = {39: ('band vault band', 'red vault red'), 58: ('band vault band', 'red vault red'),
         59: ('white red hip', 'band white hip'), 60: ('red hip band', 'white vault hip')}


def beside_line(m, n):
    if n == 41:
        tramway(m, 'x', 32, 11)
    elif n == 40:
        canal(m, n)
    elif n == 38:
        road(m, 32)
        m.box('gable', 5, 18, 7, 28, -1, 1)
        m.box('plum', 7, 18, 9, 28, -1, .8)
        m.box('gable_low', 21, 0, 30, 32, -1, .4)
        fleck(m, 'pitch', 24, 0, 31, 28, .5, Random(38), -.6)
        fleck(m, 'plum', 22, 0, 30, 30, .2, Random(39), -.5)
    elif n == 61:
        raised(m, False)
        fleck(m, 'under', 21, 0, 26, 3, .9, Random(61), -.2)
        return
    else:
        lot(m)
        m.box('soot', 3, 28, 11, 32, -1, .3)
        rng = Random(n)
        for x, row in zip((3, 21), ALONG[n]):
            for y, kind in zip((3, 12, 21), row.split()):
                little(m, kind, x, y, rng, w=8)
    raised(m)


def canal(m, n):
    """The river two pixels below its coping, shaded under the north and west walls."""
    if n == 37:
        tramway(m, 'y', 32, 11)
    else:
        road(m, 32)
    wet = {(x, y) for y, a, b in layout.canal_rows(n, True) for x in range(a, b)}
    for deep, ink, z, h in ((False, 'bank', -1, .8), (True, 'pool', -1, .85)):
        for y, a, b in layout.canal_rows(n, deep):
            m.box(ink, a, 31-y, b, 32-y, z, h)
    if n in layout.BRIDGES:
        a = layout.BRIDGES[n]
        for x0, x1 in ((a, a+2), (30-a, 32-a)):
            if n == 37:
                m.box('bank', x0, layout.CANAL-2, x1, 34-layout.CANAL, -1, 1.2)
    # The walls stand higher than the water: paint their shade on it.
    for x, y in wet:
        for step in (1, 2):
            left, above = (x-step, y), (x, y+step)
            if (x-step >= 0 and left not in wet) or (y+step < 32 and above not in wet):
                m.box('pitch' if step == 1 else 'gutter', x, 31-y, x+1, 32-y, -.1, .1)
                break
    bed = {(x, y) for y, a, b in layout.canal_rows(n, False) for x in range(a, b)}
    for x, y in bed:
        for u, v in ((x+1, y), (x, y-1)):
            if (u, v) not in bed and 0 <= u < 32 and 0 <= v < 32:
                m.box('shade', u, 31-v, u+1, 32-v, -1, .1)


def framed(m, n):
    """The mount of a picture block. The picture itself is a separate model laid on it (map_marks.py)."""
    lot(m)
    for ink, a, b, h in (('frame', 3, 29, 1.2), ('mount_low', 4, 28, 1.25), ('mount', 5, 27, 1.3), ('card', 6, 26, 1.35)):
        m.box(ink, a, a, b, b, -1, h)


def plan_piece(m, n, take=0):
    if n in BLOCKS:
        houses(m, n, take)
    elif n in layout.PICTURES:
        framed(m, n)
    elif n == 0:
        homestead(m, n)
    elif n == 8 or 10 <= n <= 14:
        works(m, n)
    elif n in (5, 68, 69, 70):
        chapel(m, n)
    elif n in GREENS:
        green(m, GREENS[n])
    elif 19 <= n <= 24 or n == 37:
        canal(m, n)
    elif n in (34, 35, 36):
        tramway(m, {34: 'x', 35: 'y', 36: 'xy'}[n], 32, 11)
    elif n in (38, 39, 40, 41, 58, 59, 60, 61):
        beside_line(m, n)
    else:       # unused numbers
        road(m, 32)


def jobs():
    """(file name, builder, printed pixels, noise seed)."""
    for n in range(layout.ROOFS):
        yield layout.roof_name(n), (lambda m, n=n: roof_piece(m, n)), layout.ROOF_SIZE, n
    # The same roof again with its wear elsewhere, so that a row of one number is not a row of one stain.
    for roof, numbers in layout.VARIANTS.items():
        for n in numbers:
            yield layout.roof_name(n), (lambda m, roof=roof: roof_piece(m, roof)), layout.ROOF_SIZE, n
    for n in range(layout.BORDERS):
        yield layout.border_name(n), (lambda m, n=n: edge(m, n, 20)), layout.ROOF_SIZE, 300 + n
    for n in range(layout.PLAN):
        yield layout.plan_name(n), (lambda m, n=n: plan_piece(m, n)), layout.PLAN_SIZE, 320 + n
    for n in layout.COURTS:
        for take in range(1, 4):
            yield f'court-{n:02d}-{take}.png', (lambda m, n=n, t=take: plan_piece(m, n, t)), layout.PLAN_SIZE, 400 + 3*n + take
    for n in range(layout.LOWBORDERS):
        yield layout.lowborder_name(n), (lambda m, n=n: edge(m, n, 32)), layout.PLAN_SIZE, 500 + n


def render(output, selected):
    todo = [job for job in jobs() if not selected or any(job[0].startswith(s) for s in selected)]
    if not todo:
        return
    scene = mapkit.studio()
    made = paints()
    for name, build, size, number in todo:
        sheet = mapkit.Sheet()
        build(sheet)
        mapkit.photograph(scene, sheet, name, made, size, output / name, layout.SAMPLES,
                          offset=(number * 40, number * 23 % 31 * 40))
