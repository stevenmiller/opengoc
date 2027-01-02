# SPDX-License-Identifier: GPL-3.0-or-later
"""Street diamonds on the same 96-unit grid as the building footprints."""
from math import cos, sin, sqrt
from random import Random

# Signs select the part of each axis occupied by paving. Two signs make a
# convex street corner. A zero leaves the pavement continuous along that axis.
EDGES = {
    'kerb_s': (0, -1), 'kerb_n': (0, 1), 'kerb_w': (-1, 0), 'kerb_e': (1, 0),
    'bend_s': (1, -1), 'bend_e': (1, 1), 'bend_n': (-1, 1), 'bend_w': (-1, -1),
}


# Where a module point lands in the frame: modules are drawn on the same grid as the floors, so one
# unit along either wall is one pixel across and half a pixel down. (Measured with marker boxes.)
GROUND = 98.5


def screen(x, y):
    return x + y, GROUND + (y - x) / 2


def ground(sx, sy):
    return (sx - 2 * (sy - GROUND)) / 2, (sx + 2 * (sy - GROUND)) / 2


def disc(m, ink, x, y, radius, z, height, wobble=None, ratio=1.0):
    # Rows of boxes along the second wall make a round or ragged patch.
    rows = int(radius / ratio) * 2
    for i in range(rows):
        dy = (i + 0.5 - rows / 2) * ratio
        span = radius * radius - dy * dy
        if span <= 0:
            continue
        half = span ** 0.5 + (wobble.uniform(-0.6, 0.6) if wobble else 0)
        m.box(ink, x - half, y + dy - ratio / 2, z, 2 * half, ratio, height)


def oil(m, x, y, r, rng):
    # A faint halo of dried spill round a darker, off-centre drip.
    disc(m, 'repair', x, y, r, -19, 0.06, rng)
    disc(m, 'tar', x + rng.uniform(-1, 1), y + rng.uniform(-1, 1), r * 0.72, -19, 0.1, rng)
    for _ in range(4):
        a = rng.uniform(0, 6.28)
        m.box('tar', x + r * 0.85 * cos(a) - 0.5, y + r * 0.85 * sin(a) - 0.5, -19, 1, 1, 0.1)


def scuff(m, x, y, length, rng):
    # Two worn tyre tracks, polished a shade lighter than the asphalt, one wheel gauge apart.
    for lane in (0, 5):
        u = x
        for _ in range(length):
            m.box('grit', u, y + lane, -19, 1.2, 0.9, 0.055)
            u += 1.1
            y += rng.choice((-0.2, 0, 0, 0.2))


def manhole(m, x, y, r):
    # A cast cover: rim, ribbed lid and a keyhole slot, seated in a ring of tar.
    disc(m, 'tar', x, y, r + 1.0, -19, 0.12)
    disc(m, 'zinc', x, y, r, -19, 0.45)
    disc(m, 'iron', x, y, r - 0.9, -19, 0.55)
    inner = r - 1.2
    for i in range(-int(inner), int(inner) + 1, 2):
        half = (inner * inner - i * i) ** 0.5
        m.box('zinc', x - half, y + i - 0.35, -19, 2 * half, 0.7, 0.7)
        m.box('zinc', x + i - 0.35, y - half, -19, 0.7, 2 * half, 0.7)
    m.box('iron', x - 0.9, y - 0.35, -19, 1.8, 0.7, 0.8)


def patch(m, x, y, w, d, rng):
    # A tar repair with a ragged edge.
    for i in range(int(d)):
        left, right = rng.uniform(-1, 0.4), rng.uniform(-0.4, 1)
        m.box('repair', x - w / 2 + left, y - d / 2 + i, -19, w - left + right, 1, 0.07)
    for i in range(0, int(d), 2):
        m.box('tar', x - w / 2 + 1, y - d / 2 + i, -19, w - 2, 0.5, 0.09)
    m.box('tar', x - w / 2, y - d / 2, -19, 0.8, d, 0.09)
    m.box('tar', x + w / 2 - 0.8, y - d / 2, -19, 0.8, d, 0.09)


def crack(m, x, y, length, rng):
    for _ in range(length):
        m.box('tar', x, y, -19, 1.3, 0.8, 0.12)
        x += 0.9
        y += rng.choice((-0.5, 0, 0.5))


def hairline(m, x, y, length, rng):
    # A hairline in the slabs, with one short branch.
    for i in range(length):
        m.box('joint', x + i * 0.8, y, -19, 0.9, 0.84, 3.06)
        if i == length // 2:
            for j in range(4):
                m.box('joint', x + i * 0.8 - j * 0.4, y + j * 0.53, -19, 0.76, 0.65, 3.08)
        y += rng.uniform(-0.6, 0.6)


REACH = {  # kind: half extents (x, y) of the footprint the stain may touch, from the drawing's own sizes
    'oil': lambda rng: (rng.uniform(1.5, 2.6),) * 2,
    'patch': lambda rng: (rng.uniform(6, 10), rng.uniform(4, 7)),
    'crack': lambda rng: (rng.randrange(5, 10), 0),
    'hairline': lambda rng: (rng.randrange(7, 12), 0),
    'scuff': lambda rng: (rng.randrange(7, 12), 0),
    'manhole': lambda rng: (rng.uniform(4.6, 5.4),) * 2,
}


def stain(m, rng, cell, kind, free, lift, taken):
    """Place one mark wholly inside the cell, clear of `free`-excluded ground and of earlier marks."""
    cx, cy = cell
    for _ in range(30):
        a, b = REACH[kind](rng)
        if kind in ('crack', 'hairline', 'scuff'):
            length = a
            hx, hy = (length * (0.55 if kind == 'scuff' else 0.45 if kind == 'crack' else 0.4) + 1,
                      4 if kind == 'scuff' else 2.5 if kind == 'hairline' else 1.5)
        else:
            hx, hy = (a / 2 + 1, b / 2 + 1) if kind == 'patch' else (a + 0.6 + (0.5 if kind == 'manhole' else 0),) * 2
        x, y = ground(rng.uniform(cx + 4, cx + 28), rng.uniform(cy + 4, cy + 28))
        corners = [(x + i * hx, y + j * hy) for i in (-1, 1) for j in (-1, 1)]
        seen = [screen(*c) for c in corners]
        box = (min(p[0] for p in seen), min(p[1] for p in seen) - lift, max(p[0] for p in seen), max(p[1] for p in seen))
        if box[0] < cx + 2 or box[2] > cx + 30 or box[1] < cy + 2 or box[3] > cy + 30:
            continue
        if any(box[0] < t[2] and t[0] < box[2] and box[1] < t[3] and t[1] < box[3] for t in taken):
            continue
        if not all(6 <= px <= 90 and 6 <= py <= 90 and free(px, py) for px, py in corners + [(x, y)]):
            continue
        taken.append(box)
        if kind == 'oil':
            oil(m, x, y, a, rng)
        elif kind == 'patch':
            patch(m, x, y, a, b, rng)
        elif kind == 'crack':
            crack(m, x - length * 0.45, y, length, rng)
        elif kind == 'hairline':
            hairline(m, x - length * 0.4, y, length, rng)
        elif kind == 'scuff':
            scuff(m, x - length * 0.55, y - 2.5, length, rng)
        elif m.variant == 1 and cx == 96:
            # Only the centre column can carry a lid. Whole-tile variant
            # one never appears on adjacent tiles (street_draw::pack_piece).
            # Reserve the same space even when absent so later wear keeps
            # its position and the random stream is unchanged.
            manhole(m, x, y, a)
        return


COVERS = .8, .9  # the rolls that make a manhole cover


def stains(m, free=lambda x, y: True, kinds=None, lift=0, chance=0.55):
    """Seeded wear, one street piece at a time: each piece decides for itself.

    A piece is a 32-pixel cell. One module supplies it and a neighbouring piece may come from
    another module, so everything here sits wholly inside one cell and away from the footprint's
    edges (and from kerbs and rails): no stain is cut by a join, and no two modules disagree."""
    road = kinds is None
    kinds = kinds or ('oil', 'patch', 'crack', 'crack', 'crack', 'scuff', 'scuff', 'scuff')
    for piece, cx, cy in getattr(m, 'cells', ()):
        rng = Random(piece * 7919 + 17)
        taken = []
        # The second mark is rarer, so some pieces stay plain and some carry two.
        # Covers keep a band of their own and go down first, so other wear can turn rarer without moving them.
        rolls = [(road and COVERS[0] <= roll < COVERS[1], roll) for roll in (rng.random(), rng.random() * 2)]
        for cover, roll in sorted(rolls, key=lambda r: not r[0]):
            if roll < chance or cover:
                kind = 'manhole' if cover else kinds[int(roll / chance * len(kinds))]
                if kind == 'manhole' and cx == 96 and m.variant in (2, 3):
                    kind = 'patch' if m.variant == 2 else 'scuff'
                stain(m, rng, (cx, cy), kind, free, lift, taken)


def asphalt(m, free=lambda x, y: True):
    m.box('asphalt', -16, -16, -22, 128, 128, 3)
    # Seeded aggregate: tiny grey stones of several shades with a few flecks of tar, identical in
    # every module, so they cannot form a seam. They carry the road's texture at this scale; larger
    # wear is chosen per street piece and stays rare, see `stains`.
    rng = Random(41)
    for _ in range(2600):
        ink = rng.choice(('aggregate', 'aggregate', 'aggregate', 'tar'))
        m.box(ink, rng.uniform(-8, 104), rng.uniform(-8, 104), -19, rng.uniform(0.6, 1.5), rng.uniform(0.6, 1.1), 0.05)
    stains(m, free)


def slabs_between(lo, hi):
    """Large flags as (x, y, w, d, ink), row by row. The two middle rows of each lot break joint by half
    a slab. The order 0, 1, 1, 0 is its own mirror image, so a turned kerb meets the same joints."""
    for row in range(lo[1]//PITCH, -(-hi[1]//PITCH)):
        shift = PITCH//2 if row % 4 in (1, 2) else 0
        for column in range(lo[0]//PITCH - 1, -(-hi[0]//PITCH) + 1):
            x, y = column*PITCH + shift, row*PITCH
            # Few slabs differ, and never one that crosses the edge of a lot.
            odd = (column % 4, row % 4)
            yield x, y, 'flag_worn' if odd in ((1, 1), (3, 3), (2, 0)) else 'flag'


# One flag: a quarter of a lot, about the depth of a doorstep to the kerb.
PITCH = 24


def paving(m, u=0, v=0, inside=False, margin=24):
    if u or v:
        # Slabs and kerb occupy the first 43 units from each paved edge; keep stains clear.
        def road(x, y):
            px, py = (x if u <= 0 else 96 - x), (y if v <= 0 else 96 - y)
            if inside:
                return px >= 47 and py >= 47
            return not ((not u or px < 47) and (not v or py < 47))
        asphalt(m, road)
    # Work from the inside of a block outwards. Slabs and kerb joints
    # repeat on divisors of 96, including at the joins between modules.
    def block(ink, x, y, w, d, height):
        m.box(ink, 96-x-w if u > 0 else x, 96-y-d if v > 0 else y, -19, w, d, height)

    width, depth = 36 if u and not inside else 120, 36 if v and not inside else 120
    if inside:
        block('joint', -24, -24, 60, 144, 2.55)
        block('joint', 36, -24, 84, 60, 2.55)
    else:
        block('joint', -margin, -24, width+margin, depth+24, 2.55)
    # The slabs run under the kerb line; cut them to the paved part, which is an L inside a corner.
    parts = ((-margin, -24, 36, 120), (36, -24, 120, 36)) if inside else ((-margin, -24, width, depth),)
    for x, y, ink in slabs_between((-margin, -24), (width, depth)):
        for a, b, c, d in parts:
            # A soft dirty arris round the slab, then the slab itself.
            for paint, trim, height in (('grime', 0.3, 2.95), (ink, 0.75, 3)):
                x0, x1 = max(a, x+trim), min(c, x+PITCH-trim)
                y0, y1 = max(b, y+trim), min(d, y+PITCH-trim)
                if x1 > x0 and y1 > y0:
                    block(paint, x0, y0, x1-x0, y1-y0, height)

    if m.cells:
        # Street pieces: hairlines chosen per piece, see `stains`.
        def slabs(x, y):
            return ((not u or (x if u < 0 else 96 - x) < 30) and (not v or (y if v < 0 else 96 - y) < 30))
        stains(m, slabs, ('hairline',), 3, 0.7)
    else:
        # Broken corners and branching hairlines, kept within individual slabs (building ground floors).
        rng = Random(7)
        for x, y in ((0, 24), (12, 60), (24, 12), (48, 48), (60, 0), (84, 24), (84, 72)):
            if x >= width or y >= depth:
                continue
            crack = rng.uniform(4, 8)
            for i in range(14):
                block('joint', x+i*0.8, y+crack, 0.9, 0.84, 3.06)
                if i == 6:
                    for j in range(6):
                        block('joint', x+i*0.8-j*0.4, y+crack+j*0.53, 0.76, 0.65, 3.08)
                crack = max(1, min(7, crack+rng.uniform(-0.72, 0.72)))

    for turn, edge, length in ((False, v, width), (True, u, depth)):
        if not edge:
            continue
        # Long kerb stones: a dirty joint along the flags, a grey top, a pale worn arris and a dark lip
        # over the gutter. Their butts fall on the same divisor of the lot as the flags.
        for i in range(36 if inside else -24, length, 12):
            butt = 11.55 if i % PITCH else 12
            for ink, offset, size, height in (('tar', 36, 7.4, 0.4), ('kerbstone', 36, 5.9, 3.3),
                                              ('grime', 36, 0.9, 3.4), ('chalk', 40.1, 0.7, 3.45),
                                              ('kerb_lip', 40.8, 1.1, 3.4)):
                # Butt the second kerb against the first, not through it.
                trim = 5.9 if inside and turn and i == 36 else 0
                x, y, w, d = i+trim, offset, butt-trim, size
                if turn:
                    x, y, w, d = y, x, d, w
                block(ink, x, y, w, d, height)
    if u and v and not inside:
        for i in range(12):
            d = sqrt(36-(i/2)**2)
            block('kerbstone', 36+i/2, 36, 0.5, d, 3.3)
            block('kerb_lip', 36+i/2, 35+d, 0.5, 1, 3.4)


def track(m, axes):
    # One pair under each lane of the double track. Our wheels are 0.74 m
    # off centre, about ten map units in the street camera.
    rails = (14, 34, 62, 82)
    def clear(x, y):
        return all(abs(c - r) > 8 for axis in axes for c in ((x if axis else y),) for r in rails)
    asphalt(m, clear)
    for axis in axes:
        for x in rails:
            for ink, offset, width, h in (('tar', -3, 6, 0.3), ('iron', -2, 4, 0.5), ('zinc', -1, 1.4, 0.8)):
                dims = (x+offset, -16, width, 128) if axis else (-16, x+offset, 128, width)
                m.box(ink, *dims[:2], -19, *dims[2:], h+axis*0.04)


def lawn(m, sides=()):
    # Only shade actual verges. Adjacent stretches of grass must not
    # have dark outlines, raised blades or a repeated mowing stripe.
    edges = ''.join({'nw': 'l', 'ne': 't', 'sw': 'b', 'se': 'r'}[s] for s in sides)
    m.lawn = (m.variant + sum(ord(e) for e in edges), edges, [])
    # Stop the turf at the two far rails. The pavement behind them is
    # already drawn, including its pedestrians and street furniture.
    if sides:
        # Let the lawn run a little under adjoining grass and recessed
        # walls (notably the nave), and past the two near edges so
        # the vertical face of the grass slab never shows at a gate.
        left = 0 if 'nw' in sides else -6
        far = 96 if 'ne' in sides else 102
        m.box('turf', left, -6, -20, 102-left, far+6, 4)
    else:
        m.box('turf', -80, -80, -20, 256, 256, 4)


def base(name):
    """`kerb_s-2` is the third separately seeded copy of `kerb_s`; see layout.add."""
    return name.partition('-')[0]


def is_ground(name):
    return base(name) in BUILDERS


# Directions name screen edges. Depth runs from the pavement into the lot;
# distance along an edge increases to screen right, even on the far bank.
SIDES = {'n': ('nw', 'ne'), 'e': ('se', 'ne'), 's': ('se', 'sw'), 'w': ('nw', 'sw')}


def strip(m, side, ink, start, end, depth, width, z, h):
    if side in ('ne', 'se'):
        depth = 96-depth-width
    if side in ('nw', 'se'):
        m.box(ink, depth, start, z, width, end-start, h)
    else:
        m.box(ink, start, depth, z, end-start, width, h)


def hedge(m, side, start, end):
    # Clipped privet inside the plinth. Keep a constant profile at the
    # joins but break up both the crown and the verge with sprigs.
    rng = Random(side)
    strip(m, side, 'moss', start, end, 9, 10, -16, 4)
    for i in range(start, end, 2):
        for depth in (10, 14, 18):
            h = (7 if depth == 14 else 5) + rng.uniform(-1, 2)
            d = depth + rng.uniform(-1, 1)
            strip(m, side, 'moss', i, i+2.2, d, 5, -16, h)
            strip(m, side, rng.choice(('grass', 'leaf')), i, i+1.6, d, 2, h-16, 0.5)
        strip(m, side, 'turf', i, i+2, 21, rng.uniform(1, 5), -16, rng.uniform(0.1, 0.4))


def fence(m, direction):
    sides = SIDES.get(direction, (direction,))
    lawn(m, sides)
    for side in sides:
        # Each bay can open onto a lawn, not just another bay. Return
        # the coping at both ends and leave the privet inside the piers.
        def rail(ink, depth, width, z, h):
            strip(m, side, ink, 0, 96, depth, width, z, h)

        hedge(m, side, 22, 72)
        if side in ('sw', 'se'):
            rail('paver', -6, 6, -16, 1)
        rail('mortar', 0, 9, -16, 15)
        for z in (-14, -8):
            for i in range(0, 96, 16):
                strip(m, side, 'quay_stone', i, i+15.6, 0, 9.3, z, 5.6)
        rail('granite', 0, 10, -2, 2)
        rail('stone', 1, 8, 0, 1.4)
        for z in (5, 13):
            strip(m, side, 'lead', 5, 91, 4, 1, z, 1)
        for i in range(12, 91, 8):
            strip(m, side, 'lead', i, i+1, 4, 1, 1, 15)
            strip(m, side, 'zinc', i, i+1, 4, 1, 16, 1)
    # One pier per corner, even where two runs meet.
    for end in dict.fromkeys(''.join(sides)):
        x, y = corner(end, 5, 5)
        m.box('quay_stone', x-5, y-5, 0, 10, 10, 13)
        m.box('stone', x-5, y-5, 13, 10, 10, 2)
        m.box('granite', x-4, y-4, 15, 8, 8, 1)


def water(m):
    # The visible waterline is well below the paving, not a blue pavement.
    m.box('river', -128, -128, -68, 352, 352, 4)
    # Broken reflections over the common noise floor. Pick a phase and
    # glint length for each piece, not a stripe across the entire module:
    # even the open river cells can be shuffled between equal masks.
    for piece, cx, cy in m.cells:
        rng = Random(71 * piece)
        for i in range(rng.randrange(2, 6)):
            x = cx + rng.uniform(7, 25)
            y = cy + rng.uniform(4, 27)
            # Stay inside both the cell and the projected ground diamond.
            if abs(x-96) + 2*abs(y-96) > 81:
                continue
            # Invert Module.prism at the waterline, not at street level.
            a, b = x/2 + y-144, x/2 - y+144
            width = rng.uniform(1.1, 2.8)
            for j in range(rng.choice((1, 1, 2, 3))):
                u, v = a + j*1.65, b - j*1.65
                w = width * rng.uniform(0.5, 1)
                m.prism('wash', ((u-w, v-w), (u+w, v+w),
                                 (u+w-0.85, v+w+0.85), (u-w-0.85, v-w+0.85)),
                        -64, 0.09 + i*0.01)


def bollard(m, u, v, z, stem=8):
    for ink, offset, size, height in (('iron', 0, 4, 1), ('lead', 1, 2.4, stem),
                                      ('iron', stem+1, 3.6, 1.4), ('zinc', stem+2.4, 2.8, 0.5)):
        m.box(ink, u-size/2, v-size/2, z+offset, size, size, height)


# Cross-section of the embankment, from the stepped wet toe up to the two
# grooves on the coping. Reuse the profile all the way around a return.
COURSES = (
    ('wash', 0, 20, -65, 1.4), ('wet_stone', 0, 16, -66, 6),
    ('granite', 0, 14, -60, 4), ('quay_stone', 0, 12, -56, 50),
    ('joint', 0, 12.5, -6, 1.5), ('stone', 0, 13, -4.5, 2),
    ('granite', 0, 13, -2.5, 1), ('coping', 1, 2, -1.5, 1.5),
    ('coping', 4, 5, -1.5, 1.5), ('coping', 10, 2, -1.5, 1.5),
)


def ashlar(m, side, start, end):
    # Project just beyond the common wall core. Keep course heights and
    # mortar lines fixed across cuts; only the lengths and wear change.
    rng = Random(f'wall:{side}:{m.variant}')
    repair = rng.randrange(12, 84)
    for row in range(5):
        z = -56 + row*10
        x = start
        while x < end:
            width = min(end-x, rng.choice((12, 16, 20, 24, 28)))
            fresh = row in (2, 3) and abs(x+width/2-repair) < 15
            if fresh:
                ink = rng.choice(('chalk', 'stone'))
            elif row == 0:
                ink = rng.choice(('granite', 'joint', 'wet_stone'))
            else:
                ink = rng.choice(('granite', 'paver', 'quay_stone', 'quay_stone'))
            strip(m, side, ink, x+0.4, x+width-0.4, 11.9, 0.42, z+0.5, 9.2)
            if not fresh and width > 8 and rng.randrange(4) == 0:
                # Runoff starts at the bed joint, thinning to drips.
                for i in range(3):
                    h = rng.uniform(2, 9)
                    u = x+1+i*1.7
                    strip(m, side, 'wet_stone' if not row else 'joint', u, u+1.5,
                          12.3, 0.13, z+9.8-h, h)
            x += width
    # Coping joints are visible on the near banks even when the courses aren't.
    for x in range(start, end, 16):
        strip(m, side, 'joint', x, x+0.9, 1, 11, -1.3, 1.45)
        if rng.randrange(3) == 0:
            strip(m, side, 'paver', x+1, min(x+16, end), 4, 5, -0.2, 0.32)


# A far wall projects through the neighbouring diamond below its copings.
# Continue it past the nominal 96 units so shared cells also see its foot.
def wall(m, side, start=-96, end=192):
    strip(m, side, 'paver', start, end, -32, 32, -20, 4)
    for ink, offset, width, z, height in COURSES:
        strip(m, side, 'joint' if ink == 'quay_stone' else ink, start, end, offset, width, z, height)
    ashlar(m, side, start, end)
    for i in range(-96, 192, 24):
        if start <= i < end:
            # Froth caught on the wet step. Leave both ends of the course
            # alone so the same profile still meets the bevel on a return.
            rng = Random(19 + i)
            for j in range(rng.randrange(2, 6)):
                u = i + rng.uniform(3, 16)
                strip(m, side, 'foam', u, u+rng.uniform(1, 4), rng.uniform(17, 22),
                      rng.uniform(0.6, 1.45), -64, 0.5+j*0.04)


def quay(m, side):
    water(m)
    wall(m, side)


def corner(direction, a, b):
    return (96-a if direction in ('s', 'e') else a,
            96-b if direction in ('n', 'e') else b)


def inlet(m, direction):
    water(m)
    # Chamfer the inside corner. The ends of the two straight runs meet
    # the bevel at a fixed distance from the corner on the pavement side.
    def bevel(ink, path, z, height):
        points = [corner(direction, a, b) for a, b in path]
        if direction in ('n', 's'):
            points.reverse()
        m.prism(ink, points, z, height)

    for side, high in zip(SIDES[direction], (direction in ('n', 'e'), direction in ('s', 'e'))):
        start, end = (-96, 48) if high else (48, 192)
        wall(m, side, start, end)
    for ink, outer, width, z, height in COURSES:
        inner = outer+width
        bevel(ink, ((outer, 48), (48, outer), (48, inner), (inner, 48)), z, height)
    # Cut the paving back to the bevel too, or a triangle of it sticks
    # through the masonry into the channel on the far bank.
    bevel('paver', ((-32, -32), (48, -32), (48, 0), (24, 24)), -20, 4)
    bevel('paver', ((-32, -32), (24, 24), (0, 48), (-32, 48)), -20, 4)
    for a, b in ((5, 35), (35, 5)):
        bollard(m, *corner(direction, a, b), -16)


def point(m, direction, origin=None):
    water(m)
    # Mitre both runs at the tip: overlapping coplanar tops render black.
    x, y = origin or corner(direction, 0, 0)
    dx = -1 if direction in ('s', 'e') else 1
    dy = -1 if direction in ('n', 'e') else 1
    m.box('paver', x-96*(1+dx), y-96*(1+dy), -20, 192, 192, 4)
    for ink, a, width, z, height in COURSES:
        b = a+width
        run = ((a, -192), (b, -192), (b, b), (a, a))
        for path in (run, [(v, u) for u, v in reversed(run)]):
            points = [(x+u*dx, y+v*dy) for u, v in path]
            if dx != dy:
                points.reverse()
            m.prism(ink, points, z, height)


# End centres are 24 pixels from the edge of the strip. The widest
# course fits that diamond, with a recessed neck under the solid cap.
PIER_COURSES = (
    ('quay_stone', 23, -66, 50), ('paver', 23, -16, 5),
    ('stone', 23, -11, 8), ('coping', 24, -3, 3),
    ('quay_stone', 21, 0, 26), ('stone', 22, 26, 3),
    ('granite', 20, 29, 3), ('stone', 22, 32, 3),
    ('coping', 24, 35, 4), ('stone', 20, 39, 3), ('coping', 16, 42, 2),
)


def bridge(m, side, pier=None):
    water(m)
    # The roadway itself comes from the kerb modules. Only the footway,
    # girder and parapet are in the bridge strip.
    strip(m, side, 'paver', -96, 192, -48, 48, -28, 11.9)
    # End the span inside the masonry. Extending it through the bank
    # leaves a cropped post at the foot of the quay on the near side.
    start, end = -96, 192
    if pier:
        x, y = corner(pier, 12, 12)
        if pier in ('n', 'w'):
            start = x
        else:
            end = x
    for ink, depth, width, z, height in (('iron', 0, 7, -44, 16), ('oak', 0, 8, -42, 2),
                                        ('oak', 0, 8, -30, 2), ('quay_stone', 0, 9, -28, 14),
                                        ('coping', 0, 10, -14, 3)):
        strip(m, side, ink, start, end, depth, width, z, height)
    # Keep the far posts below the diagonal cut at the edge of the
    # pavement. Every fourth post otherwise gets cropped to a stump.
    far = side == 'ne'
    for u in (range(-96, 192, 32) if far else range(-84, 192, 24)):
        # A post has a two-unit foot on either side of its centre.
        if not pier or start+14 < u < end-14:
            bollard(m, u, 88.5 if far else 5, -11, stem=4 if far else 8)
    for u in range(-84, 192, 24):
        if pier and (u < start or u+24 > end):
            continue
        v = 88 if side == 'ne' else 7
        m.prism('oak', ((u+24, v), (u+24, v+1.5), (u, v+1.5), (u, v)), -41, 2, slope=10)
    if pier:
        # Sink the wall half a unit into the foot. A full half-pillar
        # overlap leaves the dark wall core visible on the stone face.
        start, end = (-96, 73) if side == 'ne' else (23, 192)
        wall(m, 'nw' if pier in ('w', 'n') else 'se', start, end)
        # Behind the upper tower cells the street continues at grade.
        if pier == 'n':
            m.box('asphalt', -96, 112, -21, 96, 96, 4)
        elif pier == 'w':
            m.box('paver', -96, -48, -21, 96, 144, 4)
        elif pier == 'e':
            m.box('paver', 0, 96, -21, 144, 96, 4)
        for ink, size, z, height in PIER_COURSES:
            m.box(ink, x-size/2, y-size/2, z, size, size, height)


BUILDERS = {'asphalt': asphalt, 'pavement': paving, 'lawn': lawn,
            'water': water,
            **{f'inside_{d}': lambda m, d=d: paving(m, *EDGES[f'bend_{d}'], inside=True) for d in SIDES},
            **{f'fence_{d}': lambda m, d=d: fence(m, d) for d in (*SIDES, 'nw', 'ne', 'sw', 'se')},
            **{f'quay_{d}': lambda m, d=d: quay(m, d) for d in ('nw', 'ne', 'sw', 'se')},
            **{f'inlet_{d}': lambda m, d=d: inlet(m, d) for d in SIDES},
            **{f'point_{d}': lambda m, d=d: point(m, d) for d in SIDES},
            'end_nw': lambda m: point(m, 'w', (0, 96)),
            'end_ne': lambda m: point(m, 'e', (0, 96)),
            **{f'span_{d}': lambda m, d=d: bridge(m, d) for d in ('ne', 'sw')},
            **{f'pier_{d}': lambda m, d=d: bridge(m, 'ne' if d in ('n', 'e') else 'sw', d) for d in SIDES},
            'rail_u': lambda m: track(m, (0,)), 'rail_v': lambda m: track(m, (1,)),
            'crossing': lambda m: track(m, (0, 1)),
            **{name: lambda m, a=axes: paving(m, *a) for name, axes in EDGES.items()}}
