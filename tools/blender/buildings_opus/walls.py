# SPDX-License-Identifier: GPL-3.0-or-later
"""Street floors, seen from the front corner. Every function draws one repeatable floor.

Floors are 64 high (32 for the half floors) and stack without a gap. The rain pipe on the
return stays at 71.5 on every floor, because some upper cells reach down over the floor below.
"""
from random import Random

from .kit import SIDE, Wall

PIPE = 71.5


class Site:
    """What a floor needs: the mesh, both walls, the livery and a private random stream."""

    def __init__(self, mesh, look, column):
        self.m, self.look, self.column = mesh, look, column
        self.f, self.s = Wall(mesh, False), Wall(mesh, True)
        self.walls = self.f, self.s

    def rng(self, *key):
        return Random('/'.join(map(str, (self.column, *key))))

    def floor(self, build, rows, *args):
        self.m.lift += 32*rows
        build(self, *args)
        self.m.lift -= 32*rows


# ---- fittings -----------------------------------------------------------------------------

def dressing(k, w, x, z, wide, h, d, rng, home=True):
    """What shows behind the glass: blinds, tied curtains, a lamp or just the dark room."""
    w.quad('glass', ((x, d, z), (x+wide, d, z), (x+wide, d, z+h), (x, d, z+h)))
    roll = rng.random()
    if roll < .14:
        w.quad('lamp', ((x, d+.1, z), (x+wide, d+.1, z), (x+wide, d+.1, z+h*.62), (x, d+.1, z+h*.62)))
    if not home:
        return
    if roll < .62:
        drop = h*rng.choice((.25, .4, .5, .62))
        ink = rng.choice(('linen', 'linen', 'blind', 'blind_green'))
        w.quad(ink, ((x, d+.2, z+h-drop), (x+wide, d+.2, z+h-drop), (x+wide, d+.2, z+h), (x, d+.2, z+h)))
    elif roll < .90:
        low, top = wide*.17, wide*.46
        for a, sign in ((x, 1), (x+wide, -1)):
            w.quad('linen', ((a, d+.2, z), (a+sign*low, d+.2, z), (a+sign*low, d+.2, z+h*.35),
                             (a+sign*top, d+.2, z+h), (a, d+.2, z+h)))


def glazing(k, w, x, z, wide, h, rise, cols, rows, d, ink, rng, home=True, thick=1.35, bar=.8):
    """A framed light set back in its opening; the frame follows an arched head."""
    dressing(k, w, x, z, wide, h+rise, d+.1, rng, home)
    front = d+1.1
    for a in (x, x+wide-thick):
        w.box(ink, a, z, thick, h+(rise if rise < 4 else 1), front, d)
    w.box(ink, x, z, wide, thick, front, d)
    if rise:
        arc = w.arc(x, z+h, wide, rise)
        for (a, y), (b, t) in zip(arc, arc[1:]):
            w.quad(ink, ((a, front, y-thick), (b, front, t-thick), (b, front, t), (a, front, y)))
    else:
        w.box(ink, x, z+h-thick, wide, thick, front, d)
    for i in range(1, cols):
        w.box(ink, x+wide*i/cols-bar/2, z, bar, h+rise*.92, front-.25, d)
    for y, t in rows:
        w.box(ink, x, z+y*(h+rise)-t/2, wide, t, front+(.35 if t > 1 else -.2), d)


SASH = ((.5, 1.7),)


def sill(w, ink, x, z, wide, d=2.4):
    w.box(ink, x-1.5, z-2.4, wide+3, 2.4, d)


def head(k, w, x, z, wide, rise):
    """The dressing over an opening; z is the springing line."""
    L = k.look
    if L.head == 'flat' or rise == 0 and L.head != 'hood':
        w.box(L.trim, x-2, z, wide+4, 4.4, 1.1)
        w.box(L.trim, x+wide/2-1.6, z-.2, 3.2, 5.6, 1.8)
    elif L.head == 'hood':
        w.box(L.trim, x-2, z, wide+4, 3, 1.4)
        w.box(L.trim, x-3, z+3, wide+6, 1.6, 3)
        w.shape(L.trim, [(x-3, z+4.6), (x+wide+3, z+4.6), (x+wide/2, z+9)], 2.4)
    else:
        w.ring((L.accent, L.wall) if L.accent != L.trim else (L.trim, L.accent), x, z, wide, rise, 3.1, .7, 9)
        top = z+rise
        w.box(L.trim, x+wide/2-1.5, top-.6, 3, 4.8, 1.8)


def opening(k, w, x, z, wide, h, home=True, cols=1, rows=SASH, depth=3, key=0, plain=False):
    """A complete window. Returns nothing; the hole is cut when the wall is closed."""
    L = k.look
    rise = 0 if plain else {'flat': 0, 'hood': 0, 'segment': 2.6, 'round': wide/2}[L.head]
    if L.head == 'round' and not plain:
        h -= wide/2
    w.hole(x, z, wide, h, rise, depth, L.trim if L.head in ('hood',) else L.wall)
    glazing(k, w, x, z, wide, h, rise, cols, rows, -depth, L.sash, k.rng('w', w.side, x, z, key), home)
    sill(w, L.trim, x, z, wide)
    if plain:
        w.box(L.trim, x-1.5, z+h, wide+3, 3, .9)
    else:
        head(k, w, x, z+h, wide, rise)


def pipe(k, low=-44, high=64):
    """Rain pipe with collars; reaches down over the floor below in the same place."""
    s = k.s
    s.box('pipe', PIPE, low, 2, high-low, 2.4, .5)
    for z in range(int(low)//32*32+20, int(high), 32):
        if z > low:
            s.box('iron', PIPE-.7, z, 3.4, 1.5, 2.9)


def band(k, z, h, d, ink=None, walls=None):
    for w in walls or k.walls:
        a = 0
        w.box(ink or k.look.trim, a, z, SIDE, h, d)
    if not walls or len(walls) == 2:
        corner(k, ink or k.look.trim, z, h, d)


def corner(k, ink, z, h, d):
    # Fill the mitre where two projecting bands meet.
    k.m.block(ink, SIDE, -d, z, d, d, h)


def quoins(k, ink, z0, z1, left=True, reach=9):
    short = reach * 5.5 / 9
    for i, z in enumerate(range(int(z0), int(z1), 8)):
        h = min(7.2, z1-z)
        front, side = (reach, short) if i % 2 else (short, reach)
        k.f.box(ink, SIDE-front, z, front, h, .9)
        k.s.box(ink, 0, z, side, h, .9)
        k.m.block(ink, SIDE, -.9, z, .9, .9, h)
        if left:
            k.f.box(ink, 0, z, side-1, h, .9)


def core(k, height, low=0):
    """A lid just under the floor above, so a hairline between two floors shows masonry."""
    k.m.poly(k.look.trim, ((0, 0, height), (96, 0, height), (96, 96, height), (0, 96, height)),
             ((0, 0), (96, 0), (96, 96), (0, 96)))
    # Block the light from behind: windows look into a closed room.
    k.m.block('gloom', 14, 14, low, 70, 70, height-low-.5)


REPAIRS = {'brick_red': 'brick_oxblood', 'brick_cherry': 'brick_red', 'brick_oxblood': 'brick_brown',
           'brick_orange': 'brick_red', 'brick_buff': 'brick_orange', 'brick_brown': 'brick_oxblood',
           'brick_cream': 'brick_buff'}


def wear(k, height, low):
    """Toothed-in repairs on brick, and rain streaks from the ends of the sills on pale walls."""
    L = k.look
    for w in k.walls:
        rng = k.rng('wear', w.side, height, low)
        taken = [(h[0]-5, h[0]+h[2]+5) for h in w.holes]
        free = [a for a in range(4, 66 if w.side else 84, 2)
                if not any(a < right and a+9 > left for left, right in taken)]
        if L.wall in REPAIRS and free and rng.random() < .75:
            a, z = rng.choice(free), low + 3.2*rng.randint(3, max(4, int((height-low)/3.2)-9))
            for i in range(rng.randint(2, 4)):
                x = a + (3.2 if i % 2 else 0) - 3.2*(rng.random() < .3)
                w.quad(REPAIRS[L.wall], ((x, .12, z+3.2*i), (x+rng.choice((6.4, 9.6)), .12, z+3.2*i),
                                         (x+6.4, .12, z+3.2*i+3.2), (x, .12, z+3.2*i+3.2)))
        if L.wall in ('brick_buff', 'brick_cream', 'ashlar_lime') or L.wall.startswith('board'):
            for x, z, wide, *_ in w.holes:
                for a in (x-1, x+wide):
                    fall = rng.uniform(2, 8)
                    if z-2.4-fall > low and rng.random() < .7:
                        w.quad('stain', ((a, .14, z-2.4-fall), (a+.9, .14, z-2.4-fall), (a+.9, .14, z-2.4), (a, .14, z-2.4)))


def shell(k, height, low=0, wall=None):
    if not wall and height > 40:
        wear(k, height, low)
    for w in k.walls:
        w.close(wall or k.look.wall, 0, low, SIDE, height)
    core(k, height, low)


def lap(k):
    """Repeat the top of the floor below, so no pixel between two floors is left out."""
    if k.m.lift:
        return  # Drawn together with the floor below.
    band(k, -3.2, 3.2, 1.6 if k.look.wall.startswith('board') else 2.2)


def course(k, height=64):
    """The joint between two floors: a moulded string course with a weathered top."""
    L = k.look
    wood = L.wall.startswith('board')
    if wood:
        band(k, height-4, 4, 1.6)
        for w in k.walls:
            w.box(L.trim, 0, 0, 3.4, height, 1.2)
            w.box(L.trim, SIDE-3.4, 0, 3.4, height, 1.2)
        k.m.block(L.trim, SIDE, -1.2, 0, 1.2, 1.2, height)
        return
    band(k, height-5, 1.8, 1.1, L.accent if L.accent != L.trim else None)
    band(k, height-3.2, 3.2, 2.2)


def plinth(k, height=0, gaps=()):
    """Granite base from the pavement up to the first course, left open at the front doors."""
    k.m.block('gloom', 14, 14, -16, 78, 78, 12)
    paving(k)
    ends = [0, *(x for a, wide in sorted(gaps) for x in (a, a+wide)), SIDE]
    for w, runs in ((k.f, zip(ends[::2], ends[1::2])), (k.s, ((0, SIDE),))):
        for a, b in runs:
            w.box('granite', a, -16, b-a, 16+height-2, 1.3, -4)
            w.box('limestone', a, height-2, b-a, 2, 2)
    corner(k, 'granite', -16, 14+height, 1.3)
    corner(k, 'limestone', height-2, 2, 2)


def paving(k):
    """A strip of flags under the wall, so the coverage shape never runs out at the foot."""
    for w in k.walls:
        w.box('paving', 0, -19.5, SIDE, 3.4, 3.4)
    corner(k, 'paving', -19.5, 3.4, 3.4)


def steps(k, x, wide, top=0):
    """Steps cut back into the plinth: nothing may stand more than three units into the street."""
    for i in range(4):
        rise = (16+top)*(i+1)/4
        k.f.box('limestone', x, -16, wide, rise, 3-3*i, -13)
    for a in (x, x+wide):
        k.f.quad('granite', ((a, 1.3, -16), (a, -13, -16), (a, -13, top), (a, 1.3, top)))


def cellar(k, w, x, wide=13):
    w.box('gloom', x, -12.5, wide, 7, 1.7)
    for i in range(int(wide//3)+1):
        w.box('iron', x+i*(wide-1)/(wide//3), -12.5, 1, 7, 2.3)
    w.box('limestone', x-1, -5.5, wide+2, 1.6, 2.3)


def door(k, w, x, z, wide, h, ink, d, lights=True, leaves=1):
    leaf = wide/leaves
    for i in range(leaves):
        a = x+i*leaf
        w.quad(ink, ((a, d, z), (a+leaf, d, z), (a+leaf, d, z+h), (a, d, z+h)))
        rim = .9
        w.box(ink, a, z, leaf, rim*1.4, d+.8, d)
        for b in (a, a+leaf-rim):
            w.box(ink, b, z, rim, h, d+.8, d)
        w.box(ink, a, z+h-rim, leaf, rim, d+.8, d)
        w.box(ink, a, z+h*.38, leaf, 1.3, d+.8, d)
        if lights:
            w.quad('glass', ((a+rim+.3, d+.3, z+h*.42), (a+leaf-rim-.3, d+.3, z+h*.42),
                             (a+leaf-rim-.3, d+.3, z+h-1.6), (a+rim+.3, d+.3, z+h-1.6)))
        w.box('oak_dark', a+leaf*.25, z+3, leaf*.5, h*.26, d+.4, d)
    w.box('brass', x+(wide/2+.6 if leaves > 1 else wide-2.4), z+h*.36, 1.2, 3.4, d+1.5, d)


def lamp(k, w, x, z, d=4.5):
    w.box('iron', x, z+5, 1, 1, d)
    w.box('iron', x-1, z+4.6, 3, 1.4, d+1.4, d-1.6)
    w.box('lamp', x-.8, z, 2.6, 4.6, d+1.2, d-1.4)


def awning(k, x, wide, z, reach=11, drop=8, stripes=None):
    """Canvas on a folding frame, striped down the fall, with a scalloped valance."""
    L = k.look
    f = k.f
    n = stripes or max(4, round(wide/4))
    pitch = wide/n
    for i in range(n):
        ink = L.stripe if i % 2 else L.cloth
        a, b = x+i*pitch, x+(i+1)*pitch
        f.quad(ink, ((a, 1.6, z), (b, 1.6, z), (b, reach, z-drop), (a, reach, z-drop)))
        mid = (a+b)/2
        f.quad(ink, ((a, reach, z-drop), (b, reach, z-drop), (b, reach, z-drop-2.6),
                     (mid, reach, z-drop-4), (a, reach, z-drop-2.6)))
    for a in (x, x+wide):
        f.quad(L.cloth, ((a, 1.6, z), (a, reach, z-drop), (a, reach, z-drop-2.6), (a, 1.6, z-drop-1)))


def goods(k, w, x, z, wide, h, d, rng):
    """A dressed shop window: a pale back cloth, a shelf and simple stacked shapes."""
    w.quad('gloom', ((x, d, z), (x+wide, d, z), (x+wide, d, z+h), (x, d, z+h)))
    w.quad('lamp', ((x, d+.05, z+h*.55), (x+wide, d+.05, z+h*.55), (x+wide, d+.05, z+h), (x, d+.05, z+h)))
    for level, tall in ((z, h*.36), (z+h*.50, h*.26)):
        w.box('oak', x, level, wide, 1, d+1.2, d)
        a = x+1
        while a < x+wide-4:
            size = rng.choice((3, 4, 5))
            ink = rng.choice(('linen', 'goods_red', 'goods_blue', 'gilt', 'cream', 'bottle', 'rust'))
            tallness = tall*rng.uniform(.5, 1)
            w.box(ink, a, level+1, size-.8, tallness, d+1, d)
            a += size


def sign(w, x, z, wide, h, ground, d):
    """A plain painted fascia between two gilt mouldings. The shops carry no names."""
    w.box(ground, x, z, wide, h, d)
    w.box('gilt', x+1.4, z+.5, wide-2.8, .7, d+.25)
    w.box('gilt', x+1.4, z+h-1.2, wide-2.8, .7, d+.25)


# ---- ground floors ------------------------------------------------------------------------

def house(k):
    """The same street front on a two-storey row house, without the iron stair."""
    balcony(k, escape=False)


def shop(k):
    """Shopfront: bulkheads, big lights under small transoms, a recessed door and a fascia."""
    L, f, s = k.look, k.f, k.s
    rng = k.rng('shop')
    wood = L.shop
    entry = (k.column + k.column//8) % 3          # door left, centre or right
    lefts = {0: (24, 58), 1: (6, 61), 2: (6, 40)}[entry]
    x = {0: 6, 1: 38, 2: 74}[entry]
    wide = 29 if entry == 1 else 32
    dw = 20 if entry == 1 else 16
    f.hole(3, -13, 90, 60, 0, 1.2, wood)
    # Glazed bays.
    for a in lefts:
        f.box(wood, a-1.5, -13, wide+3, 13, .6, -1.2)
        for i in range(2):
            f.box('oak_dark', a+1.5+i*wide/2, -10.5, wide/2-3, 8, .95)
        goods(k, f, a, 1, wide, 31, -5, rng)
        f.box(wood, a-1.5, -.5, wide+3, 2, 2)
        for i in range(4):
            f.box(wood if i in (0, 3) else 'brass', a-.8+i*(wide+.2)/3, 0, 1.4 if i in (0, 3) else .9, 46, 1.1, -1)
        f.box(wood, a-1, 32, wide+2, 1.8, 1.4, -1)
        f.quad('glass', ((a, -1.6, 34), (a+wide, -1.6, 34), (a+wide, -1.6, 46), (a, -1.6, 46)))
        for i in range(1, 6):
            f.box(wood, a+i*wide/6-.45, 34, .9, 12, .6, -1.6)
    # A deep porch: checked floor, side lights and the door at the back.
    f.quad(wood, ((x, -5, -13), (x+dw, -5, -13), (x+dw, -5, 46), (x, -5, 46)))
    f.quad(wood, ((x, 1, -13), (x, -5, -13), (x, -5, 46), (x, 1, 46)))
    f.quad(wood, ((x+dw, 1, -13), (x+dw, -5, -13), (x+dw, -5, 46), (x+dw, 1, 46)))
    f.quad('limestone', ((x, 1.4, -13), (x+dw, 1.4, -13), (x+dw, -5, -13), (x, -5, -13)))
    door(k, f, x+1.5, -13, dw-3, 45, L.door if L.door != wood else 'oak', -4.6)
    f.quad('lamp', ((x+1.6, -4.6, 34), (x+dw-1.6, -4.6, 34), (x+dw-1.6, -4.6, 45), (x+1.6, -4.6, 45)))
    # Cast-iron pilasters, fascia and cornice.
    for a in (0, 91.5):
        f.box(wood, a, -14, 4.5, 62, 2.4)
        f.box('gilt', a+.6, 38, 3.3, 1.4, 2.8)
        f.box(wood, a-.5, -16, 5.5, 5, 3.2)
        f.box(wood, a-.4, 45, 5.3, 13, 4)
    sign(f, 4.5, 46.6, 87, 12, wood, 2.6)
    f.box(wood, 0, 58, 96, 2, 5)
    f.box('lead', 0, 60, 96, 1, 5.6)
    k.m.block(wood, 96, -5, 58, 3, 5, 2)
    f.box('limestone', 0, -16, 96, 3, 3)
    paving(k)
    if L.stripe != L.cloth:
        for a in lefts:
            awning(k, a-1, wide+2, 46, 11, 9)
    else:
        a0, a1 = min(lefts), max(lefts)+wide
        if entry == 1:
            awning(k, 5, 86, 46, 9, 8, 14)
        else:
            awning(k, a0-1, a1-a0+2, 46, 9, 8, 12)
    # The return: one display light by the corner, then plain masonry.
    k.s.box('granite', 0, -16, 96, 14, 1.3)
    k.s.box('limestone', 0, -2, 96, 2, 2)
    corner(k, 'granite', -16, 14, 1.3)
    s.box(wood, 0, -2, 4, 60, 2)
    s.hole(6, 4, 24, 40, 0, 2, wood)
    goods(k, s, 6, 4, 24, 28, -4, rng)
    for i in range(4):
        s.box(wood, 5.3+i*8, 4, 1.3 if i in (0, 3) else .9, 40, .8, -2)
    s.box(wood, 5, 31, 26, 1.8, 1.2, -2)
    s.quad('glass', ((6, -1.8, 33), (30, -1.8, 33), (30, -1.8, 44), (6, -1.8, 44)))
    s.box(wood, 4, 1.8, 28, 2.4, 2.2)
    s.box(wood, 0, 47, 34, 11, 1.8)
    s.box('gilt', 1.5, 48, 31, .7, 2.1)
    s.box('gilt', 1.5, 56, 31, .7, 2.1)
    s.box(wood, 0, 58, 35, 2, 3)
    opening(k, s, 46, 14, 15, 34, home=False, plain=True, rows=((.33, .8), (.66, .8)), cols=2)
    for i in range(4):
        s.box('iron', 47.5+i*4, 14, .8, 34, .4, -.6)
    pipe(k, -12)
    k.f.holes, held = [(0, 0, 96, 60, 0, 0, L.wall)], k.f.holes
    wear(k, 64, 0)
    k.f.holes = held
    for w in k.walls:
        w.close(L.wall, 0, 0, SIDE, 64)
    core(k, 64)
    k.s.box(L.trim, 0, 60.8, 96, 3.2, 2.2)
    k.f.box(L.trim, 0, 61, 96, 3, 3)
    corner(k, L.trim, 61, 3, 2.2)


def flats(k):
    """Tenement entrance: a recessed stoop between two parlour windows."""
    f = k.f
    plinth(k, 2, ((39, 18),))
    for a in (8, 67):
        opening(k, f, a, 14, 21, 36, cols=2, key='g')
        cellar(k, f, a+3)
    portal(k, 39, 18)
    side_ground(k)
    pipe(k, -14)
    course(k)
    shell(k, 64)


def portal(k, x, wide, canopy=False):
    L, f = k.look, k.f
    f.hole(x, 0, wide, 46, 0, 9, L.trim)
    door(k, f, x+1, 0, wide-2, 35, L.door, -9, leaves=2 if wide > 16 else 1)
    f.quad('lamp', ((x, -9, 36), (x+wide, -9, 36), (x+wide, -9, 46), (x, -9, 46)))
    for i in range(1, 4):
        f.box(L.sash, x+i*wide/4-.4, 36, .8, 10, -8, -9)
    f.box(L.sash, x, 35, wide, 1.6, -7.6, -9)
    for a in (x-4.5, x+wide):
        f.box(L.trim, a, 0, 4.5, 46, 2.2)
        f.box(L.trim, a-.6, 0, 5.7, 4, 3)
        f.box(L.trim, a-.6, 43, 5.7, 3, 3)
    f.box(L.trim, x-6, 46, wide+12, 4, 4)
    f.box(L.trim, x-7, 50, wide+14, 2, 6)
    if canopy:
        f.box('iron', x-6, 50, wide+12, 2.2, 12)
        for i in range(8):
            f.box('gilt', x-5+i*(wide+10)/7.3, 48.4, 1.6, 1.8, 12.2, 11.6)
    else:
        f.shape(L.trim, [(x-7, 52), (x+wide+7, 52), (x+wide/2, 58.5)], 4.6)
    steps(k, x, wide)
    for a in (x-2.4, x+wide+1.2):
        # Iron rail beside the opening, on the plinth.
        for z in (-15, -5):
            f.box('iron', a, z, 1.2, 9.6, 2.9, 1.3)
        f.box('iron', a-.5, 3.6, 2.2, 1.2, 3.4)
    lamp(k, f, x-8.5, 30)
    lamp(k, f, x+wide+7, 30)


def walkup(k):
    """Rooms over a yard: a plain street door, paired sashes and a gated passage to the back."""
    L, f = k.look, k.f
    plinth(k, 2, ((8, 14), (66, 20)))
    f.hole(8, 0, 14, 44, 0, 7, L.trim)
    door(k, f, 9, 0, 12, 34, L.door, -7)
    f.quad('lamp', ((8, -7, 35), (22, -7, 35), (22, -7, 44), (8, -7, 44)))
    f.box(L.sash, 8, 34.4, 14, 1.4, -5.8, -7)
    f.box(L.sash, 14.6, 35, .8, 9, -6, -7)
    f.box(L.trim, 4.5, 44, 21, 3.6, 1.6)
    f.box(L.trim, 3.5, 47.6, 23, 1.8, 5)
    for a in (5, 23):
        f.shape(L.trim, [(a, 38), (a+2.2, 38), (a+2.2, 47.6), (a, 47.6)], 3.4)
    steps(k, 8, 14)
    lamp(k, f, 27, 32)
    for a in (33, 49):
        opening(k, f, a, 14, 13, 35, key='wu')
        cellar(k, f, a+1, 11)
    # The passage: an arched tunnel with a boarded dado and an iron gate folded half open.
    rise = 8
    f.hole(66, -16, 20, 52, rise, 9, L.wall)
    f.quad('gloom', ((66, -9, -16), (86, -9, -16), (86, -9, 46), (66, -9, 46)))
    f.quad('lamp', ((72, -8.9, 4), (80, -8.9, 4), (80, -8.9, 26), (72, -8.9, 26)))
    f.quad('paving', ((66, 1, -15.6), (86, 1, -15.6), (86, -9, -15.6), (66, -9, -15.6)))
    f.ring((L.trim, L.accent), 66, 36, 20, rise, 3.4, .9, 9)
    f.box(L.trim, 74.4, 43, 3.2, 6, 2)
    for i in range(4):
        f.box('iron', 67+i*2.7, -14, 1, 38+i*1.5, -1, -2)
    for z in (-10, 16):
        f.box('iron', 66, z, 10.5, 1.2, -.8, -2)
    side_ground(k)
    pipe(k, -14)
    course(k)
    shell(k, 64)


def side_ground(k, home=True):
    """The quiet return of a residential ground floor."""
    s = k.s
    if k.column % 3 == 0 and not k.look.wall.startswith('board'):
        opening(k, s, 40, 16, 14, 30, home, plain=True, key='sg')
        # A bricked-up opening keeps its lintel and sill.
        s.box(k.look.trim, 8.5, 13.6, 17, 2.4, 1.6)
        s.box(k.look.trim, 8.5, 46, 17, 3, .9)
        s.quad(k.look.wall, ((10, .25, 16), (24, .25, 16), (24, .25, 46), (10, .25, 46)), ((3, 0), (17, 0), (17, 30), (3, 30)))
    else:
        for a in (12, 42):
            opening(k, s, a, 14, 14, 34, home, plain=True, key='sg')
    cellar(k, s, 26, 12)


def cafe(k):
    """Boarding house: a canopied portal between two canted parlour bays."""
    plinth(k, 2, ((39, 18),))
    for a in (5, 67):
        bay(k, a, 24)
    portal(k, 39, 18, canopy=True)
    side_ground(k)
    pipe(k, -14)
    course(k)
    shell(k, 64)


def bay(k, x, wide):
    """A canted bay window on a panelled apron, with a lead roof."""
    L, m = k.look, k.m
    out, cant = 6.5, 5
    ink = L.shop if L.shop != 'cream' else L.sash

    def outline(d, grow=0):
        return ((x-grow, 0), (x+cant-grow/2, -d-grow), (x+wide-cant+grow/2, -d-grow), (x+wide+grow, 0))

    m.loft('granite', outline(2), -16, outline(out), -11)
    m.loft('granite', outline(out), -11, outline(out), -2)
    m.loft('limestone', outline(out, .8), -2, outline(out, .8), 0)
    m.loft(ink, outline(out), 0, outline(out), 11)
    m.loft(L.trim, outline(out, .8), 11, outline(out, .8), 13)
    m.loft('gloom', outline(out-1.2), 13, outline(out-1.2), 46)
    m.loft(ink, outline(out, .4), 46, outline(out, .4), 51)
    m.loft(ink, outline(out, 1.4), 51, outline(out, 1.4), 53)
    m.loft('lead', outline(out, 1), 53, outline(.6), 59)
    f = k.f
    rng = k.rng('bay', x)
    a, w = x+cant, wide-2*cant
    dressing(k, f, a, 13, w, 33, out-1, rng)
    for i in range(3):
        f.box(ink, a-.8+i*(w+.3)/2, 13, 1.5, 33, out+.2, out-1.2)
    f.box(ink, a, 34, w, 1.5, out+.1, out-1.2)
    for p, q in ((x, x+cant), (x+wide, x+wide-cant)):
        # Side lights stand on the canted faces.
        f.quad('glass', ((p, .2, 14), (q, out-1, 14), (q, out-1, 45), (p, .2, 45)))
        f.quad('linen', ((p, .4, 30), (q, out-.8, 30), (q, out-.8, 45), (p, .4, 45)))
        f.box(ink, p-.6, 13, 1.2, 33, 1.2)
        f.quad(ink, ((p, .6, 33), (q, out-.4, 33), (q, out-.4, 34.6), (p, .6, 34.6)))
    f.box('oak_dark' if ink != 'oak' else L.trim, x+cant+1, 2.5, w-2, 6.5, out+.4)


def depot(k):
    """Town house ground floor: channelled masonry, a columned porch and tall barred windows."""
    L, f, s = k.look, k.f, k.s
    plinth(k, 2, ((9, 17),))
    porch(k, 9, 17)
    for a in (46, 72):
        rise = 7.5
        f.hole(a, 12, 15, 30, rise, 3.4, L.trim)
        glazing(k, f, a, 12, 15, 30, rise, 2, ((.55, 1.4),), -3.4, L.sash, k.rng('dg', a))
        sill(f, L.trim, a, 12, 15)
        f.ring((L.trim, L.trim), a, 42, 15, rise, 3.2, .8)
        f.box(L.trim, a+5.8, 49, 3.4, 6, 2)
        # Bellied window guard.
        for i in range(6):
            f.box('iron', a+.4+i*2.7, 11, .9, 13, 2.6, 2)
        f.box('iron', a-.5, 23, 16, 1.1, 2.9)
        cellar(k, f, a+1.5, 12)
    for a in (12, 42):
        opening(k, s, a, 14, 14, 34, plain=True, key='dg')
    channels(k, 2, 56)
    pipe(k, -14)
    band(k, 57, 2, 1.4)
    band(k, 59, 5, 3)
    shell(k, 64)


def channels(k, z0, z1):
    # Deep horizontal joints, only on dressed stone.
    if not k.look.wall.startswith('ashlar'):
        quoins(k, k.look.trim, z0, z1)
        return
    for z in range(z0+8, z1, 8):
        for w in k.walls:
            holes = sorted((h[0]-3, h[0]+h[2]+3) for h in w.holes if h[1] < z < h[1]+h[3]+h[4]+3)
            a = 0
            for b, c in [*holes, (SIDE, SIDE)]:
                if b > a:
                    w.box('gloom', a, z-.45, b-a, .8, .12)
                a = max(a, c)


def porch(k, x, wide):
    """Two columns carry an entablature over the front door."""
    L, f = k.look, k.f
    f.hole(x, 0, wide, 44, 0, 9, L.trim)
    door(k, f, x+1, 0, wide-2, 33, L.door, -9)
    f.quad('lamp', ((x, -9, 34), (x+wide, -9, 34), (x+wide, -9, 44), (x, -9, 44)))
    for i in range(1, 4):
        f.box(L.sash, x+i*wide/4-.4, 34, .8, 10, -8, -9)
    for a in (x-3, x+wide+3):
        f.box('limestone', a-3, -16, 6, 16, 3)
        f.column(L.trim, a, 0, 45, 2.3, 2.6)
    f.box(L.trim, x-7, 45, wide+14, 5, 5.6)
    f.box(L.trim, x-8, 50, wide+16, 2.2, 8)
    for i in range(6):
        f.box(L.trim, x-6+i*(wide+10)/5, 52, 2, 5, 7, 5)
    f.box(L.trim, x-7, 56.6, wide+14, 1.6, 7.4, 4.8)
    steps(k, x, wide)
    lamp(k, f, x+wide+8, 28)


def bank(k):
    """Factory ground floor on a stone base: barred lights either side of a goods door."""
    L, f, s = k.look, k.f, k.s
    plinth(k, 4, ((35, 26),))
    f.hole(35, 0, 26, 38, 4, 7, L.wall)
    f.ring((L.trim, L.accent), 35, 38, 26, 4, 3.4, .9, 9)
    f.box(L.trim, 46.2, 41, 3.6, 6.4, 2)
    door(k, f, 36, 0, 24, 31, L.metal if L.metal not in ('cream', 'white') else 'bottle', -7, lights=False, leaves=2)
    f.quad('glass', ((35, -7, 32), (61, -7, 32), (61, -7, 42), (35, -7, 42)))
    for i in range(1, 6):
        f.box('iron', 35+i*26/6-.4, 32, .8, 10, -6.3, -7)
    f.box('oak', 35, 31, 26, 1.6, -5.4, -7)
    for a in (35.6, 48.6):
        # Iron straps and braces on the two leaves.
        for z in (7, 24):
            f.box('iron', a, z, 11.8, 1.1, -5.7, -7)
        f.quad('oak', ((a, -5.9, 8), (a+1.4, -5.9, 8), (a+11.8, -5.9, 24), (a+10.4, -5.9, 24)))
    steps(k, 35, 26)
    for w, bays in ((f, ((6, 21), (69, 21))), (s, ((7, 20), (40, 20)))):
        for a, wide in bays:
            factory_light(k, w, a, 14, wide, 32, bars=True)
            cellar(k, w, a+wide/2-6, 12)
    piers(k, 4, 58)
    pipe(k, -14)
    course(k)
    shell(k, 64)


def factory_light(k, w, x, z, wide, h, bars=False):
    """Segment-headed steel window with a pivoting centre light."""
    L = k.look
    rise = 3
    w.hole(x, z, wide, h, rise, 3, L.wall)
    rng = k.rng('fl', w.side, x, z)
    cols = 4 if wide > 16 else 3
    glazing(k, w, x, z, wide, h, rise, cols, tuple((i/5, .8) for i in range(1, 5)), -3, 'zinc' if L.sash in ('cream', 'white', 'sand') else 'verdigris' if L.sash == 'bottle' else L.sash, rng, home=False, thick=1.1)
    # Broken, painted and lamp-lit panes; one tilted sash.
    pw, ph = wide/cols, (h+rise)/5
    for _ in range(rng.randint(1, 3)):
        i, j = rng.randrange(cols), rng.randrange(1, 4)
        ink = rng.choice(('linen', 'blind', 'zinc', 'lamp'))
        w.quad(ink, ((x+i*pw+.5, -2.6, z+j*ph+.5), (x+(i+1)*pw-.5, -2.6, z+j*ph+.5),
                     (x+(i+1)*pw-.5, -2.6, z+(j+1)*ph-.5), (x+i*pw+.5, -2.6, z+(j+1)*ph-.5)))
    w.ring((L.accent, L.trim) if L.accent != L.trim else (L.trim, L.wall), x, z+h, wide, rise, 3, .7, 9)
    sill(w, L.trim, x, z, wide)
    if bars:
        for i in range(int(wide//4)+1):
            w.box('iron', x+.5+i*(wide-2)/(wide//4), z, .9, h, .6, -.4)
        for y in (z+9, z+22):
            w.box('iron', x, y, wide, .9, .9, 0)


def piers(k, z0, z1):
    for a in (0, 29.5, 62.5, 92.5):
        k.f.box(k.look.wall, a, z0, 3.5, z1-z0, 1.5)
    for a in (0, 32, 63.5):
        k.s.box(k.look.wall, a, z0, 3.5, z1-z0, 1.5)
    k.m.block(k.look.wall, SIDE, -1.5, z0, 1.5, 1.5, z1-z0)


def workshop(k):
    """A single-storey yard building: wagon doors, one wide light and a low parapet roof."""
    L, f, s = k.look, k.f, k.s
    plinth(k, 0, ((8, 38),))
    for a, wide in ((8, 38),):
        f.hole(a, -16, wide, 56, 0, 4, L.wall)
        door(k, f, a+.5, -16, wide-1, 55, 'bottle' if k.column % 3 else 'oak', -4, lights=False, leaves=3)
        for z in (2, 25):
            f.box('iron', a+1, z, wide-2, 1.1, -2.8, -4)
        for i in range(3):
            f.quad('glass', ((a+3+i*12.4, -3, 28), (a+10+i*12.4, -3, 28), (a+10+i*12.4, -3, 36), (a+3+i*12.4, -3, 36)))
        f.box(L.trim, a-3, 40, wide+6, 5, 1.6)
    factory_light(k, f, 58, 10, 28, 28)
    for a in (8, 40):
        factory_light(k, s, a, 10, 20, 28)
    pipe(k, -14, 54)
    band(k, 48, 2, 1.2)
    band(k, 58, 2.4, 2.4)
    shell(k, 60)
    k.m.lift += 60
    from . import roofs
    k.m.block(('gravel', 'tar', 'lead')[k.column % 3], 3, 3, 0, 90, 90, 1)
    for u, v, w, d in ((0, 0, 96, 4), (92, 4, 4, 92), (0, 4, 4, 92), (4, 92, 88, 4)):
        k.m.block('limestone', u, v, 0, w, d, 4 if v < 90 and u or u+v == 0 else 2)
    if k.column % 2:
        roofs.skylight(k, 30, 26, 44, 24)
    else:
        roofs.skylight(k, 26, 22, 24, 18)
        roofs.skylight(k, 58, 44, 24, 18)
    roofs.chimney(k, 74, 66 if k.column % 2 else 22, 9, 13, 20, 2)
    k.m.lift -= 60


# ---- upper floors -------------------------------------------------------------------------

def storey(k):
    """The floor over a shop: four rhythms of tall sashes."""
    lap(k)
    L, f = k.look, k.f
    if L.bays == 0:
        for a in (8, 39, 70):
            opening(k, f, a, 13, 18, 37, cols=2)
    elif L.bays == 1:
        for a in (6, 25, 57, 76):
            opening(k, f, a, 13, 14, 37)
        for a in (21.5, 72.5):
            f.box(L.trim, a, 10.6, 2, 2.4, 2.4)
    elif L.bays == 2:
        # Wide lights with narrow sashes at each side.
        for a in (7, 54):
            for b, wide in ((a, 8), (a+10, 15), (a+27, 8)):
                f.hole(b, 13, wide, 36, 0, 3, L.trim)
                glazing(k, f, b, 13, wide, 36, 0, 2 if wide > 10 else 1, ((.62, 1.5),), -3, L.sash, k.rng('c', b))
            for b in (a-2, a+8, a+25, a+35):
                f.box(L.trim, b, 10.6, 2, 41, 1.6)
            f.box(L.trim, a-3, 10.6, 41, 2.4, 2.6)
            f.box(L.trim, a-3, 49, 41, 4, 2.2)
            f.box(L.trim, a-4, 53, 43, 1.6, 3.6)
    else:
        oriel(k, 31)
        for a in (8, 75):
            opening(k, f, a, 13, 14, 37)
    side_upper(k)
    if L.bays != 2 and not L.wall.startswith('board'):
        # Leave the sash, sill and projecting arch clear on both faces of the corner.
        pier = min(SIDE - max(x+w for x, _, w, *_ in f.holes), min(h[0] for h in k.s.holes))
        quoins(k, L.accent, 0, 58, left=False, reach=pier-3.2)
    pipe(k)
    course(k)
    shell(k, 64)


def side_upper(k, home=True):
    for a in (10, 41):
        opening(k, k.s, a, 14, 15, 35, home, key='su')


def oriel(k, x):
    """A panelled metal bay, repeated on every floor over the shop."""
    L, m, f = k.look, k.m, k.f
    ink = L.metal if L.metal not in ('black', 'iron') else L.shop
    wide, out, cant = 34, 7.5, 6

    def outline(d, grow=0):
        return ((x-grow, 0), (x+cant-grow/2, -d-grow), (x+wide-cant+grow/2, -d-grow), (x+wide+grow, 0))

    m.loft(ink, outline(.8), 1, outline(out), 8)
    m.loft(ink, outline(out), 8, outline(out), 12)
    m.loft(ink, outline(out, 1), 11, outline(out, 1), 13)
    m.loft('gloom', outline(out-1.2), 13, outline(out-1.2), 50)
    m.loft(ink, outline(out), 50, outline(out), 58)
    m.loft(ink, outline(out, 1.2), 58, outline(out, 1.2), 60.5)
    m.loft('lead', outline(out, .8), 60.5, outline(out-2), 63.5)
    a, w = x+cant, wide-2*cant
    dressing(k, f, a, 13, w, 37, out-1, k.rng('oriel'))
    for i in range(3):
        f.box(ink, a-.8+i*(w+.3)/2, 13, 1.5, 37, out+.2, out-1.2)
    f.box(ink, a, 32, w, 1.6, out+.1, out-1.2)
    for p, q in ((x, x+cant), (x+wide, x+wide-cant)):
        f.quad('glass', ((p, .2, 14), (q, out-1, 14), (q, out-1, 49), (p, .2, 49)))
        f.quad(ink, ((p, .6, 32), (q, out-.5, 32), (q, out-.5, 33.6), (p, .6, 33.6)))
        f.box(ink, p-.6, 13, 1.2, 37, 1.2)
    for i in range(2):
        f.box('gilt' if ink in ('bottle', 'oxblood', 'navy') else L.trim, a+1.5+i*w/2, 8.5, w/2-3, .8, out+.3)


def balcony(k, escape=True):
    """Tenement floor: paired sashes on the street, a fire escape on the return."""
    lap(k)
    f, s = k.f, k.s
    for a in (6, 24, 58, 76):
        opening(k, f, a, 13, 14, 36, key='b')
    rng = k.rng('box')
    for a in (6, 24, 58, 76):
        if rng.random() < .3:
            f.box('oak', a, 11.6, 14, 3, 4, 1.5)
            for i in range(5):
                f.box(rng.choice(('leaf', 'leaf', 'flower')), a+.6+i*2.7, 14.2, 2.3, rng.uniform(1.5, 3.2), 3.8, 1.8)
    for a in (12, 39) if escape else (39,):
        opening(k, s, a, 13, 14, 36, key='bs')
    if escape:
        fire_escape(k)
    pipe(k)
    course(k)
    shell(k, 64)


def fire_escape(k):
    """Grated landing, raking stair and drop ladder, repeating every floor."""
    s = k.s
    ink = 'iron'
    a0, a1, out = 7, 58, 9.5
    for i in range(6):
        s.box(ink, a0, 9.6, a1-a0, .9, 1+i*1.75, .2+i*1.75)
    s.box(ink, a0, 9.2, a1-a0, 1.6, out+.4, out-.6)
    for z in (15.5, 21.5):
        s.box(ink, a0, z, a1-a0, 1.1, out+.3, out-.5)
        for a in (a0, a1-1):
            s.box(ink, a, z, 1, 1.1, out)
    for a in range(a0, a1+1, 6):
        s.box(ink, min(a, a1-1), 9.6, 1, 12.6, out+.2, out-.5)
    for a in (a0+1, a1-2):
        # Brackets under the landing.
        s.quad(ink, ((a, 0, 0), (a, out, 7), (a, out, 5.6), (a, 0, -2)))
        s.quad(ink, ((a, 0, 0), (a+1.2, 0, 0), (a+1.2, out, 7), (a, out, 7)))
    # The stair climbs from the left of this landing to the right of the next one.
    for d in (3.6, 8):
        for low in (0, 9):
            s.quad(ink, ((16, d, 8+low), (18.4, d, 8+low), (50, d, 64+low), (47.6, d, 64+low)) if low == 0 else
                   ((17, d, 17), (18.2, d, 17), (44, d, 63), (42.8, d, 63)))
    for i in range(14):
        t = i/14
        s.box(ink, 17+31*t, 9+55*t, 3, .9, 8, 3.6)
    for a in (55.5, 61.5):
        s.box(ink, a, -28, 1.1, 36, 4.2, 3.2)
    for z in range(-26, 7, 5):
        s.box(ink, 55.5, z, 7, .9, 4, 3.4)


def mill(k):
    """Town house floor: long windows under alternating pediments, iron balconettes."""
    lap(k)
    L, f, s = k.look, k.f, k.s
    for i, a in enumerate((9, 40.5, 72)):
        f.hole(a, 9, 15, 38, 0, 3.4, L.trim)
        glazing(k, f, a, 9, 15, 38, 0, 2, ((.30, 1), (.66, 1.5)), -3.4, L.sash, k.rng('m', a))
        for b in (a-2.6, a+15):
            f.box(L.trim, b, 9, 2.6, 38, 1.3)
        f.box(L.trim, a-3.4, 47, 21.8, 3, 1.9)
        f.box(L.trim, a-4.2, 50, 23.4, 1.5, 3.6)
        if i % 2 == k.column % 2:
            f.shape(L.trim, [(a-4.2, 51.5), (a+19.2, 51.5), (a+7.5, 56.5)], 3)
        else:
            f.shape(L.trim, f.arc(a-4.2, 51.5, 23.4, 5), 3)
        f.box(L.trim, a-4, 5.8, 23, 2, 5.4)
        for b in range(8):
            f.box('iron', a-3+b*2.9, 7.8, .8, 8, 5.2, 4.5)
        f.box('iron', a-3.4, 15.4, 21.8, 1.1, 5.4, 4.4)
    for a in (12, 41):
        opening(k, s, a, 12, 14, 36, plain=True, key='ms')
    quoins(k, L.trim, 0, 58)
    pipe(k)
    course(k)
    shell(k, 64)


def office(k):
    """Loft floor of a factory or warehouse: three wide steel lights between brick piers."""
    lap(k)
    f, s = k.f, k.s
    for a in (6, 37.5, 69):
        factory_light(k, f, a, 11, 21, 37)
    for a in (7, 39):
        factory_light(k, s, a, 11, 21, 37)
    piers(k, 0, 58)
    for a in (14, 46, 78):
        # Tie-rod plates.
        f.box('iron', a+1, 55, 3, 3, 1)
    pipe(k)
    course(k)
    shell(k, 64)


# ---- half floors --------------------------------------------------------------------------

def crown(k, z, d=4, step=8):
    """A bracketed cornice whose top edge is at z."""
    L = k.look
    ink = L.metal
    band(k, z-9, 1.4, 1.2, ink)
    for w in k.walls:
        for a in range(2, 96, step):
            w.box(ink, a, z-7, 2.4, 4.6, d-.8)
            w.box(ink, a, z-8.6, 2.4, 1.8, 1.6)
    band(k, z-7.4, 5, .8, ink)
    band(k, z-2.6, 1.2, d-.4, ink)
    band(k, z-1.4, 1.4, d+.2, ink)


def attic(k):
    """Top half floor over shops: small lights in a panelled frieze under a metal cornice."""
    lap(k)
    L = k.look
    for w, xs in ((k.f, (8, 28, 56, 76)), (k.s, (10, 41))):
        for a in xs:
            w.hole(a, 6, 12, 13, 0, 2.4, L.trim)
            glazing(k, w, a, 6, 12, 13, 0, 2, (), -2.4, L.sash, k.rng('a', w.side, a), thick=1.1)
            sill(w, L.trim, a, 6, 12, 1.8)
            w.box(L.trim, a-1, 19, 14, 2, 1)
    crown(k, 32)
    pipe(k, 0, 23)
    shell(k, 32)


def loft(k):
    """Top half floor of the flats: an arcaded corbel table over round lights."""
    lap(k)
    L = k.look
    for w, xs in ((k.f, (9, 29, 57, 77)), (k.s, (12, 42))):
        for a in xs:
            w.hole(a, 5, 10, 7, 5, 2.4, L.wall)
            glazing(k, w, a, 5, 10, 7, 5, 2, (), -2.4, L.sash, k.rng('l', w.side, a), thick=1.1)
            sill(w, L.trim, a, 5, 10, 1.8)
            w.ring((L.trim, L.accent), a, 12, 10, 5, 2.2, .7, 7)
        ink = L.accent if L.accent != 'limestone' else L.trim
        for a in range(0, 96, 8):
            w.box(ink, a+.6, 22, 2.4, 3.4, 1.4)
            w.box(ink, a+.6, 24.4, 2.4, 1.6, 2.4)
    band(k, 25.8, 2.4, 2.6, L.wall)
    band(k, 28.2, 1.4, 3.2)
    band(k, 29.6, 2.4, 3.9, L.trim)
    pipe(k, 0, 22)
    shell(k, 32)


# ---- brick warehouse ----------------------------------------------------------------------

def hall_walls(k):
    """Gabled warehouse: a cart door, a loading door above it under the hoist beam."""
    L, f, s = k.look, k.f, k.s
    plinth(k, 2, ((34, 28),))
    f.hole(34, -16, 28, 48, 14, 4.5, L.wall)
    f.ring((L.trim, L.accent), 34, 32, 28, 14, 4, 1, 11)
    f.box(L.trim, 46, 45, 4, 7, 2.2)
    f.quad('oak', ((34, -4.4, -16), (62, -4.4, -16), (62, -4.4, 46), (34, -4.4, 46)))
    for i in range(8):
        f.box('oak_dark', 34+i*3.6, -16, .7, 62, -4.1, -4.5)
    for a in (34, 48.6):
        for z in (-15, 7, 30):
            f.box('oak_dark', a, z, 13.4, 2, -3.4, -4.5)
        f.quad('oak_dark', ((a, -3.6, -13), (a+2, -3.6, -13), (a+13.4, -3.6, 7), (a+11.4, -3.6, 7)))
        f.quad('oak_dark', ((a+11.4, -3.6, 9), (a+13.4, -3.6, 9), (a+2, -3.6, 30), (a, -3.6, 30)))
    f.box('gloom', 47.7, -16, .7, 62, -3.3, -4.5)
    for a in (31.5, 61.5):
        f.box('limestone', a, -16, 3, 11, 2.6)
    for a in (8, 74):
        for z, h in ((12, 28), (56, 20)):
            f.hole(a, z, 14, h, 3, 3, L.wall)
            glazing(k, f, a, z, 14, h, 3, 3, tuple((i/4, .8) for i in range(1, 4)), -3, L.sash, k.rng('h', a, z), home=False, thick=1.1)
            f.ring((L.trim, L.wall), a, z+h, 14, 3, 2.8, .7, 7)
            sill(f, L.trim, a, z, 14)
    # Loading door, landing and hoist.
    f.hole(40, 58, 16, 24, 4, 3.5, L.wall)
    f.ring((L.trim, L.accent), 40, 82, 16, 4, 3, .8, 7)
    door(k, f, 40, 58, 16, 27, 'oak', -3.4, lights=False, leaves=2)
    f.box('oak', 37, 55.4, 22, 2.4, 7)
    f.box('iron', 47, 96, 2, 2.2, 13)
    f.box('iron', 47.4, 82, 1, 14, 12.2, 11.4)
    f.box('iron', 46.6, 79, 2.6, 3, 12.6, 11)
    # A round light in the gable.
    f.box(L.trim, 41, 104, 14, 2.2, 1.6)
    f.hole(43, 107, 10, 5, 5, 2.4, L.trim)
    glazing(k, f, 43, 107, 10, 5, 5, 2, (), -2.4, L.sash, k.rng('h', 'top'), home=False, thick=1)
    f.ring((L.trim, L.trim), 43, 112, 10, 5, 2.4, .8, 7)
    # Long side: arched lights between buttresses.
    for a in (9, 41):
        for z, h in ((14, 28), (56, 18)):
            s.hole(a, z, 18, h, 3, 3, L.wall)
            glazing(k, s, a, z, 18, h, 3, 4, tuple((i/4, .8) for i in range(1, 4)), -3, L.sash, k.rng('hs', a, z), home=False, thick=1.1)
            s.ring((L.trim, L.wall), a, z+h, 18, 3, 2.8, .7, 7)
            sill(s, L.trim, a, z, 18)
    for a in (0, 32.5, 64, 90):
        s.box(L.wall, a, 2, 5, 70, 2)
        s.quad(L.trim, ((a, 0, 76), (a, 2.4, 72), (a+5, 2.4, 72), (a+5, 0, 76)))
    s.box(L.trim, 0, 49, 96, 2, 1.2)
    f.box(L.trim, 0, 49, 32, 2, 1.2)
    f.box(L.trim, 64, 49, 32, 2, 1.2)
    pipe(k, -12, 80)
