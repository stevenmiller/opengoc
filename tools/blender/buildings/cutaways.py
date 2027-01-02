# SPDX-License-Identifier: GPL-3.0-or-later
"""Open floors shown when the camera cuts a building down: three upper floors and three basements.

The broken wall runs round all four sides. The floor lies well below its top, so the two near walls
hide the front of the room and the far ones stand up behind it.
"""
from math import cos, pi, sin
from random import Random

SIDE = 96
THICK = 8
STONE = ('bluestone', 'bluestone', 'bluestone_dark', 'bluestone_dark', 'rubble')
AMBER = ('timber', 'timber', 'timber_pale', 'timber', 'timber_dark')


def masonry(m, low, top, floor, seed):
    """Rough blocks to a torn edge. `low` is the foot outside, `floor` the foot inside."""
    rng = Random(f'cut:{seed}')
    t, inner = THICK, SIDE-2*THICK
    m.box('lead', 0, 0, low, SIDE, t-.5, top-3-low)
    m.box('lead', SIDE-t+.5, t-.5, low, t-.5, SIDE-t+.5, top-3-low)
    m.box('lead', 0, t-.5, floor, t-.5, SIDE-t+.5, top-3-floor)
    m.box('lead', t-.5, SIDE-t+.5, floor, SIDE-2*t+1, t-.5, top-3-floor)

    def course(place, start, end, foot, height):
        # Uneven blocks, a shade apart; the joint is the dark core behind them.
        a = start
        while a < end:
            w = min(end-a, rng.uniform(6, 13))
            place(rng.choice(STONE), a, foot, w-.5, height-.6)
            a += w

    front = lambda ink, a, z, w, h: m.box(ink, a, -.7, z, w, .8, h)
    side = lambda ink, a, z, w, h: m.box(ink, SIDE-.1, a, z, .8, w, h)
    left = lambda ink, a, z, w, h: m.box(ink, t-.6, a, z, .8, w, h)
    back = lambda ink, a, z, w, h: m.box(ink, a, SIDE-t-.2, z, w, .8, h)
    for place, foot, start, end in ((front, low, 0, SIDE), (side, low, 0, SIDE),
                                    (left, floor, t, SIDE-t), (back, floor, t, SIDE-t)):
        rows = max(2, round((top-3-foot)/6))
        step = (top-3-foot)/rows
        for i in range(rows):
            course(place, start, end, foot+i*step, step)

    # The torn top: tilted lumps of several heights, pale where the break is fresh.
    for u, v, w, d in ((0, 0, SIDE, t), (SIDE-t, t, t, SIDE-t), (0, t, t, SIDE-t), (t, SIDE-t, inner, t)):
        along = w > d
        end = max(w, d)
        a = 0
        while a < end:
            step = min(end-a, rng.uniform(3.5, 8))
            h = rng.choice((1.5, 2.5, 3.5, 4.5, 5.5))
            ink = rng.choice(('bluestone', 'rubble', 'bluestone', 'rubble'))
            lean = rng.uniform(-.8, .8), rng.uniform(-.8, .8)
            x, y, p, q = (u+a, v, step, d) if along else (u, v+a, w, step)
            m.prism(ink, ((x+.2, y+.2), (x+p-.2, y+.2), (x+p-.2, y+q-.2), (x+.2, y+q-.2)), top-4, h,
                    rng.uniform(-1.2, 1.2), lean)
            if rng.random() < .55:
                s = rng.uniform(1.5, 3)
                m.box('zinc' if rng.random() < .3 else 'rubble', x+rng.uniform(0, max(.1, p-s)),
                      y+rng.uniform(0, max(.1, q-s)), top-4+h, s, s, rng.uniform(.6, 1.6))
            a += step


def beam(m, u, v, z, w, d, h, ink='timber'):
    """A squared timber with a sunlit arris, checks along the grain and a dark underside."""
    m.box('timber_dark', u, v, z, w, d, h)
    m.box(ink, u-.2, v-.2, z+h*.35, w+.4, d+.4, h*.65)
    # One pale check along the sunny edge.
    if w > d:
        m.box('timber_pale', u+1, v+.4, z+h, w-2, 1.1, .25)
    else:
        m.box('timber_pale', u+.4, v+1, z+h, 1.1, d-2, .25)


def planks(m, z, u0, v0, u1, v1, seed, gaps=()):
    """Boards along the first wall with worn ends, butt joints and nail lines."""
    rng = Random(f'boards:{seed}')
    m.box('tar', u0, v0, z-3, u1-u0, v1-v0, 1.6)
    v = v0
    while v < v1-.5:
        u = u0
        while u < u1:
            w = min(u1-u, rng.uniform(20, 46))
            if not any(a < u+w and u < c and b < v+4 and v < d for a, b, c, d in gaps):
                m.box(rng.choice(AMBER), u, v, z-1.4+rng.uniform(0, .5), w-.5, 4.3, 1.4)
            else:
                for a, b, c, d in gaps:
                    if b < v+4 and v < d:
                        for p, q in ((u, min(u+w, a)), (max(u, c), u+w)):
                            if q-p > 1:
                                m.box(rng.choice(AMBER), p, v, z-1.4, q-p-.3, 4.3, 1.4)
            u += w
        m.box('timber_dark', u0, v+4.3, z-1.5, u1-u0, .8, 1.2)
        v += 5.1


def stair(m, u, v, width, foot, head, steps, run, posts=True):
    """A flight falling along +u: pale treads, dark risers, a raking string on the near side."""
    rise = (head-foot)/steps
    for i in range(steps):
        a, z = u+i*run, head-(i+1)*rise
        m.box('timber_dark', a, v+1, z-1.6, run+.5, width-2, 1.6)
        m.box('timber_pale', a, v, z, run+1.8, width, 1.4)
        m.box('timber_dark', a-.3, v+1, z+1.4, .8, width-2, rise-1.2)
        # Saw-cut string, open below so the dark shows under the flight.
        m.box('timber', a-.2, v-.4, z-6, run+.7, 1.6, 7)
        m.box('timber_dark', a-.2, v+width-1, z-6, run+.7, 1.6, 7)
    if posts:
        for a, top in ((u+run*1.2, head-2*rise), (u+run*(steps*.55), head-rise*(steps*.55+1))):
            m.box('timber', a, v, foot, 3, 3, top-foot-3)
            m.box('timber_dark', a, v+width-4, foot, 3, 3, top-foot-3)


def drum(m, u, v, z, length, r, inks, along='v'):
    """A lying cylinder in thin courses."""
    n = 14
    for i in range(n):
        a = pi*i/n
        h0, h1 = r-r*cos(a), r-r*cos(a+pi/n)
        half = r*sin(a+pi/n/2)
        ink = inks[min(len(inks)-1, i*len(inks)//n)]
        if along == 'v':
            m.box(ink, u-half, v, z+h0, 2*half, length, h1-h0+.05)
        else:
            m.box(ink, u, v-half, z+h0, length, 2*half, h1-h0+.05)


def barrel(m, u, v, z, r=4.5, h=11):
    for low, tall, grow, ink in ((0, 2, 0, 'timber_dark'), (2, 1, .5, 'iron'), (3, h-6, .7, 'timber'),
                                 (h-3, 1, .5, 'iron'), (h-2, 2, 0, 'timber_dark')):
        q = r+grow
        c = q*.42
        m.prism(ink, ((u-q, v-c), (u-c, v-q), (u+q, v-c), (u+c, v-q)), z+low, tall)
        m.box(ink, u-q, v-c, z+low, 2*q, 2*c, tall)
        m.box(ink, u-c, v-q, z+low, 2*c, 2*q, tall)
        d = q*.75
        m.box(ink, u-d, v-d, z+low, 2*d, 2*d, tall)
    m.box('tar', u-r*.6, v-r*.6, z+h, 1.2*r, 1.2*r, .2)


def ladder(m, u, v, z, height, lean):
    for d in (0, 7):
        m.prism('timber_pale', ((u, v+d), (u+1.4, v+d), (u+1.4, v+d+1.4), (u, v+d+1.4)), z, height, lean=(0, lean))
    n = int(height//4)
    for i in range(1, n):
        m.box('timber', u, v+lean*i/n, z+height*i/n, 1.4, 8.4, 1.1)


# ---- upper floors: the wall top is at 12 and the skirting of the storey below at 0 ---------

TOP = 12
STREET, HEAD, FLOOR = -16, 0, -34


def furnished(m, seed, low, plan):
    """Keep the original perimeter and vary only the room inside it."""
    basement = low < STREET
    masonry(m, STREET if basement else -4, HEAD if basement else TOP, low, seed)
    z = -16 if basement else 1
    if basement:
        m.box('joint', 7, 7, z-2, 82, 82, 2)
        for i in range(8):
            for j in range(8):
                m.box(('lead', 'granite', 'joint')[(i*j+plan) % 3], 8+i*10, 8+j*10, z, 9.6, 9.6, .4)
    else:
        planks(m, z, 7, 7, 89, 89, seed)

    def table(u, v, w, d):
        for a in (u+1, u+w-4):
            for b in (v+1, v+d-4):
                m.box('timber_dark', a, b, z, 3, 3, 9)
        beam(m, u, v, z+9, w, d, 2)
        m.box('chalk', u+4, v+3, z+11.4, 7, 6, .4)
        m.box('wine', u+w-7, v+4, z+11.4, 3, 3, 4)

    def crate(u, v):
        m.box('timber', u, v, z, 15, 14, 12)
        for a in (u+1, u+12):
            m.box('timber_pale', a, v-.2, z, 2, 14.4, 13)
        for b in range(4):
            m.box('oak', u+3, v+b*3.5, z+12, 9, 3, .6)

    def rug(u, v, w, d, ink):
        for inset, colour in enumerate((ink, 'sand', ink)):
            a = inset*2
            m.box(colour, u+a, v+a, z+.6+inset*.2, w-2*a, d-2*a, .2)

    if plan == 0:  # dining room
        rug(20, 24, 56, 44, 'tile')
        table(28, 39, 40, 15)
        for u in (32, 55):
            for v in (29, 56):
                beam(m, u, v, z+1, 9, 9, 6)
    elif plan == 1:  # dispatch office
        for u in (18, 53):
            table(u, 53, 26, 13)
            beam(m, u+8, 40, z, 10, 10, 7)
        beam(m, 12, 22, z, 50, 6, 10, 'oak')
    elif plan == 2 and basement:  # washhouse
        for u in (22, 41, 60):
            barrel(m, u, 58, z, 8, 10)
            m.box('smoke', u-5, 53, z+10.2, 10, 10, .2)
            m.box('zinc', u-4, 55, z+10.4, 6, 1, .2)
        table(14, 20, 32, 15)
        crate(62, 23)
    elif plan == 2:  # sleeping quarters
        rug(23, 41, 45, 17, 'smoke')
        for v in (16, 61):
            beam(m, 18, v, z, 39, 18, 6)
            m.box('sand', 19, v+1, z+6, 37, 16, 2)
            m.box('tile', 30, v, z+6, 25, 18, 3)
            for u in (33, 36, 51):
                m.box('wheat', u, v, z+9, 1, 18, .3)
            m.box('chalk', 21, v+3, z+8, 6, 12, 2)
    elif plan == 3:  # cooperage
        for u in (21, 36, 51):
            for v in (49, 65):
                barrel(m, u, v, z, 6, 14)
        table(35, 18, 41, 14)
    elif plan == 4:  # warehouse aisle
        for u in (16, 58):
            for v in (20, 37, 54):
                crate(u, v)
        barrel(m, 41, 68, z)
    elif plan == 5:  # packing bench
        table(19, 54, 54, 16)
        for u, v in ((17, 18), (34, 18), (17, 34)):
            crate(u, v)
        barrel(m, 65, 32, z, 6, 13)
    elif plan == 6:  # carpet shop
        for u, ink in ((15, 'tile'), (39, 'smoke'), (63, 'oak')):
            rug(u, 24, 18, 48, ink)
    elif plan == 7:  # reading room
        table(24, 22, 16, 51)
        table(55, 22, 16, 51)
        for v in (26, 42, 58):
            beam(m, 43, v, z, 9, 9, 6)
    else:  # counter with stores behind
        beam(m, 13, 38, z, 55, 8, 12, 'oak')
        beam(m, 60, 46, z, 8, 22, 12, 'oak')
        crate(20, 57)
        barrel(m, 47, 65, z, 6, 13)


def joists(m):
    """The boards are gone: heavy amber timbers over the dark of the floor below."""
    low = -13
    if m.variant:
        return furnished(m, 'joists', low, m.variant-1)
    masonry(m, -4, TOP, low, 'joists')
    m.box('tar', 6, 6, low-1, 84, 84, 1.2)
    # A little lath and fallen plaster in the bays, kept far down in the shade.
    rng = Random('lath')
    for u, v in ((24, 26), (48, 22), (28, 50), (52, 54), (73, 50), (30, 74), (56, 76)):
        for _ in range(7):
            m.box(rng.choice(('bluestone_dark', 'lead', 'bluestone_dark', 'joint')), u+rng.uniform(-8, 7), v+rng.uniform(-7, 6), low+.2,
                  rng.uniform(3, 8), rng.uniform(1.5, 4), rng.uniform(.3, 1.4))
    for v in (12, 39, 66):
        beam(m, 7, v, -3.5, 82, 8.5, 8, 'timber')
    for v, spans in ((20.5, (14, 40, 66)), (47.5, (24, 52)), (74.5, (14, 42, 68))):
        for u in spans:
            beam(m, u, v, -3, 7, 18.5 if v < 74 else 14, 6, 'timber_pale' if u in (40, 24, 68) else 'timber')
    # Plate along the two far walls, where the joists were housed.
    beam(m, 8, 80, -3.5, 80, 7, 7.5)
    beam(m, 8, 20, -3.5, 5, 60, 7, 'timber_dark')
    # A few boards still nailed down by the right-hand wall and a broken length leaning on it.
    for i in range(5):
        m.box(AMBER[i % 4], 72+i*.4, 50+i*4.4, 5, 16-i*1.2, 4, 1.2)
    m.prism('timber_pale', ((62, 45), (66, 45), (66, 48), (62, 48)), 4, 13, lean=(17, 9))
    m.prism('timber', ((80, 74), (83, 74), (83, 77), (80, 77)), 4, 10, lean=(-12, -8))


def boards(m):
    """A whole boarded floor, with the head of a stair by the right-hand wall."""
    floor = 1
    if m.variant:
        return furnished(m, 'boards', floor-14, m.variant+2)
    masonry(m, -4, TOP, floor-14, 'boards')
    well = 62, 54, 88, 76
    planks(m, floor, 7, 7, 89, 89, 'boards', (well,))
    m.box('tar', 60, 52, floor-15, 30, 26, 1)
    for i in range(5):
        m.box('timber_pale', 64+i*4.6, 55, floor-1-i*2.6, 5, 20, 1.2)
        m.box('timber_dark', 64+i*4.6, 55, floor-3.6-i*2.6, .8, 20, 2.8)
    for u in (62, 75, 87):
        m.box('timber', u, 52.5, floor, 1.8, 1.8, 10)
    m.box('timber_pale', 62, 52.7, floor+9, 26.8, 1.6, 1.4)
    for u in range(65, 87, 4):
        m.box('timber_dark', u, 53, floor, .9, .9, 9)
    # Dust, a pale rug mark and rubble by the walls.
    for u, v in ((12, 40), (30, 82), (50, 84), (10, 66)):
        m.box('granite', u, v, floor, 4, 3, 1.6)
        m.box('zinc', u+3, v+2, floor, 2, 2, 1)


def rooms(m):
    """A boarded floor with the stubs of two partitions and a doorway between them."""
    floor = 1
    if m.variant:
        furnished(m, 'rooms', floor-6, m.variant+5)
        beam(m, 81, 16, floor, 6, 65, 10, 'oak')
        beam(m, 11, 78, floor, 76, 6, 10, 'oak')
        return
    masonry(m, -4, TOP, floor-6, 'rooms')
    planks(m, floor, 7, 7, 89, 89, 'rooms')
    rng = Random('stubs')
    for u, v, w, d in ((8, 50, 27, 5), (47, 50, 7, 5), (49, 55, 5, 33)):
        along = w > d
        a, end = 0, max(w, d)
        while a < end:
            step = min(end-a, rng.uniform(3.5, 6))
            x, y, p, q = (u+a, v, step, d) if along else (u, v+a, w, step)
            h = rng.uniform(4.5, 9)
            m.box('bluestone', x, y, floor, p-.2, q, h)
            m.box(rng.choice(('rubble', 'rubble', 'zinc')), x, y, floor+h, p-.4, q-.2, rng.uniform(.8, 1.6))
            a += step
        m.box('timber_dark', u-.3, v-.6, floor, w+.6, .8, 1.8)
    for u, v in ((40, 60), (43, 66), (20, 58), (58, 84)):
        m.box('granite', u, v, floor, 3, 2.4, 1.4)


# ---- basements: the pavement is at -16 and the wall top just above the first course -------

def flight(m):
    """A long stair climbs from the cellar floor to the missing hall above it."""
    if m.variant:
        return furnished(m, 'flight', FLOOR, m.variant+2)
    masonry(m, STREET, HEAD, FLOOR, 'flight')
    m.box('lead', 6, 6, FLOOR-1, 84, 84, 1.2)
    rng = Random('damp')
    for _ in range(26):
        m.box(rng.choice(('tar', 'joint', 'smoke', 'granite')), rng.uniform(12, 78), rng.uniform(12, 78), FLOOR+.2,
              rng.uniform(4, 11), rng.uniform(3, 8), .2)
    # Landing on trestle legs at the head, then ten steps down to the right.
    v, width, u = 56, 23, 21
    beam(m, u-6, v-.5, HEAD-1, 10, width+1, 4)
    for a in (u-5, u+1):
        for b in (v, v+width-3):
            m.box('timber', a, b, FLOOR, 3, 3, -FLOOR-1)
    m.prism('timber_dark', ((u-4, v-.6), (u-2, v-.6), (u-2, v+.6), (u-4, v+.6)), FLOOR+4, 26, lean=(16, 0))
    stair(m, u+4, v, width, FLOOR+1, HEAD+3, 9, 5.6)
    # Shelf on the left wall with jars and tins, and barrels under it.
    m.box('timber', 8, 22, -15, 7, 32, 1.4)
    for b in (24, 50):
        m.box('timber_dark', 8, b, -21, 5, 1.6, 6)
    for i, (ink, h) in enumerate((('enamel', 6), ('smoke', 5), ('wine', 4), ('enamel', 7), ('sand', 4), ('tile', 5),
                                  ('smoke', 6))):
        m.box(ink, 10, 23.5+i*4.2, -13.6, 3, 3, h)
    barrel(m, 17, 50, FLOOR)
    barrel(m, 18, 38, FLOOR, 4, 9)
    m.box('timber_dark', 60, 47, FLOOR, 10, 7, 7)
    m.box('timber', 60, 47, FLOOR+7, 10, 7, .8)


def cellar(m):
    """A gravel floor between stone piers, with a fallen timber and old pipework."""
    floor = -26
    if m.variant:
        return furnished(m, 'cellar', floor, m.variant-1)
    masonry(m, STREET, HEAD, floor, 'cellar')
    m.box('joint', 6, 6, floor-1, 84, 84, 1.2)
    rng = Random('gravel')
    for _ in range(420):
        u, v = rng.uniform(8, 86), rng.uniform(8, 86)
        shade = u < 22 or v > 74
        m.box(rng.choice(('joint', 'granite', 'lead') if shade else ('granite', 'paver', 'chalk', 'joint', 'paver')),
              u, v, floor+.2, rng.uniform(.8, 2.4), rng.uniform(.8, 2.4), rng.uniform(.2, .8))
    for u, v, h in ((8, 78, 24), (78, 78, 19), (8, 44, 14)):
        for i in range(int(h//5)):
            m.box(('rubble', 'bluestone', 'rubble')[(i+u) % 3], u, v, floor+5*i, 10, 10, 4.7)
        m.box('stone', u+1, v+1, floor+h//5*5, 7, 7, 1.4)
    m.prism('timber', ((20, 70), (24, 70), (24, 74), (20, 74)), floor, 25, lean=(-8, 11))
    m.prism('timber_dark', ((52, 74), (55, 74), (55, 77), (52, 77)), floor, 17, lean=(20, 6))
    # A run of pipe on brackets and a capped riser.
    m.box('iron', 40, 80, floor+9, 38, 2.2, 2.2)
    m.box('zinc', 40, 80, floor+11, 38, 1, .5)
    m.box('iron', 40, 62, floor+9, 2.2, 20, 2.2)
    m.box('iron', 40, 62, floor, 2.2, 2.2, 11)
    m.box('rust', 39, 61, floor+4, 4.2, 4.2, 1.6)
    for u in (54, 70):
        m.box('timber_dark', u, 79.4, floor, 2, 2, 9)


def boiler(m):
    """A riveted boiler on brick cradles, its flue and pipes going up where the floor was."""
    if m.variant:
        return furnished(m, 'boiler', FLOOR+4, m.variant+5)
    masonry(m, STREET, HEAD, FLOOR+4, 'boiler')
    floor = FLOOR+4
    m.box('lead', 6, 6, floor-1, 84, 84, 1.2)
    rng = Random('coal')
    for _ in range(60):
        m.box(rng.choice(('tar', 'iron', 'joint', 'rust')), rng.uniform(10, 82), rng.uniform(10, 82), floor+.2,
              rng.uniform(2, 6), rng.uniform(2, 5), rng.uniform(.2, 1))
    for v in (40, 64):
        m.box('rust', 38, v, floor, 28, 6, 7)
        m.box('clay', 38, v-.3, floor+3, 28, 6.6, .8)
    skin = ('iron', 'bluestone_dark', 'oak', 'bluestone', 'rubble', 'rubble', 'zinc')
    drum(m, 52, 36, floor+4, 40, 14, skin)
    for v in (36, 48, 61, 73):
        drum(m, 52, v, floor+3.2, 2, 14.8, ('iron', 'oak', 'bluestone_dark', 'bluestone_dark', 'rubble'))
    # The near end: a dished plate, a fire door and the gauge glass.
    drum(m, 52, 34.6, floor+6, 1.6, 12, ('iron', 'bluestone_dark', 'bluestone', 'oak'))
    m.box('iron', 46, 33.4, floor+10, 12, 1.4, 8)
    m.box('tile', 47.5, 33, floor+11.5, 9, .6, 5)
    m.box('brass', 60, 33.6, floor+20, 2, 1, 6)
    for a, b, h in ((52, 66, 11), (44, 48, 8)):
        m.box('bluestone', a-3, b-3, floor+30, 6, 6, h)
        m.box('oak', a-3.8, b-3.8, floor+30+h-2, 7.6, 7.6, 1.8)
        m.box('tar', a-2, b-2, floor+30+h, 4, 4, .3)
    m.box('oak', 20, 76, floor, 3, 3, 28)
    m.box('oak', 20, 76, floor+24, 26, 3, 3)
    m.box('zinc', 18.8, 74.8, floor+14, 5.4, 5.4, 1.6)
    barrel(m, 20, 52, floor, 4.5, 12)


BUILDERS = {'cutaway': joists, 'cutaway_boards': boards, 'cutaway_rooms': rooms,
            'cutbase': flight, 'cutbase_cellar': cellar, 'cutbase_boiler': boiler}


def allowance(m, name):
    """Paint under the outer edge of the coverage shape. Nothing may cross the open floor."""
    if name.startswith('cutbase'):
        for x, y, w, d in ((-32, -32, 160, 32), (SIDE, 0, 32, 128)):
            m.box('sand', x, y, -19, w, d, 3)
    else:
        m.front('sand', 0, -4, SIDE, 2, 1.4)
        m.side('sand', 0, -4, SIDE, 2, 1.4)
        m.box('sand', SIDE, -1.4, -4, 1.4, 1.4, 2)
