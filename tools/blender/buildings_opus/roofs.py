# SPDX-License-Identifier: GPL-3.0-or-later
"""Roofs. Coordinates start on top of the last wall.

A cap may only rise as far as the back edge of its own lot, seen from the street camera:
the height of anything at (u, v) stays below min(u, 96-v).
"""
from .kit import SIDE
from .walls import band, glazing


def coping(k, height=8, ink=None):
    """Parapet on all four sides: masonry outside, a pale weathered coping on top."""
    L, m = k.look, k.m
    wall = L.wall if not L.wall.startswith('board') else 'brick_red'
    t = 4
    for u, v, w, d in ((0, 0, SIDE, t), (SIDE-t, t, t, SIDE-t), (0, t, t, SIDE-t), (t, SIDE-t, SIDE-2*t, t)):
        # The two back walls stay under the skyline of the lot and show only their inner side.
        rear = u == 0 and v == t or v == SIDE-t
        h = .4 if rear else height
        m.block(wall, u, v, -2, w, d, h+2)
        m.block(L.trim if L.trim != 'brownstone' else 'limestone', u-.6, v-.6, h, w+1.2, d+1.2, 1.2 if rear else 1.8)
    band(k, -3, 3, 2.6, L.metal)
    band(k, -.4, 1.4, 3.1, L.metal)


def deck(k, ink):
    m = k.m
    m.block(ink, 2, 2, -3, 92, 92, 4)
    if ink in ('flags', 'pale_gravel'):
        return
    # Felt laps, run to an outlet at the back.
    for u in range(16, 92, 13):
        m.block('lead' if ink != 'lead' else 'tar', u, 4, 1, .8, 88, .25)


def chimney(k, u, v, w, d, top, pots=2, ink=None):
    """Brick stack with an oversailing cap and clay pots; `top` is the height of the cap."""
    m, L = k.m, k.look
    wall = ink or ('brick_red' if L.wall[:5] in ('board', 'ashla') else L.wall)
    m.block('lead', u-1.2, v-1.2, 0, w+2.4, d+2.4, 2.4)
    m.block(wall, u, v, 0, w, d, top)
    m.block(wall, u-.9, v-.9, top-4.5, w+1.8, d+1.8, 1.6)
    m.block('limestone', u-1.3, v-1.3, top, w+2.6, d+2.6, 1.8)
    for i in range(pots):
        a, b = (u+w*(i+.5)/pots, v+d/2) if w >= d else (u+w/2, v+d*(i+.5)/pots)
        m.tube('clay', a, b, 2, 1.6, top+1.8, top+7.5, 10)
        m.tube('gloom', a, b, 1.2, 1.2, top+7.5, top+7.7, 10)


def skylight(k, u, v, w, d, low=5, high=13):
    """A glazed ridge lantern; the front slope faces the street."""
    m = k.m
    m.block('zinc', u-1, v-1, 1, w+2, d+2, low-1)
    mid = v+d*.55
    m.poly('skylight', ((u, v, low), (u+w, v, low), (u+w, mid, high), (u, mid, high)), ((u, v), (u+w, v), (u+w, mid), (u, mid)))
    m.poly('skylight', ((u, v+d, low), (u+w, v+d, low), (u+w, mid, high), (u, mid, high)), ((u, v), (u+w, v), (u+w, mid), (u, mid)))
    m.poly('zinc', ((u+w, v, low), (u+w, v+d, low), (u+w, mid, high)), ((v, 0), (v+d, 0), (mid, high)))
    n = max(3, round(w/6))
    for i in range(n+1):
        a = u+(w-.9)*i/n
        m.poly('iron', ((a, v, low+.3), (a+.9, v, low+.3), (a+.9, mid, high+.3), (a, mid, high+.3)), ((0, 0),)*4)
    m.block('zinc', u-.5, mid-.7, high, w+1, 1.4, 1)


def bulkhead(k, u, v, w=20, d=18, h=18):
    """Stair head: a brick hut with a door to the roof and a sloping lead cap."""
    m, L = k.m, k.look
    wall = 'brick_red' if L.wall[:5] in ('board', 'ashla') else L.wall
    m.block(wall, u, v, 0, w, d, h)
    m.block('gloom', u+w*.3, v-.3, 1, w*.42, .4, 13.6)
    m.block(L.metal if L.metal not in ('cream', 'white') else 'bottle', u+w*.34, v-.6, 1, w*.34, .4, 12.6)
    m.block('limestone', u+w*.24, v-1, 14.6, w*.54, 1.2, 1.6)
    m.block('lead', u-1.4, v-1.6, h, w+2.8, d+3.2, 1.6)
    m.block('zinc', u-.6, v-.8, h+1.6, w+1.2, d+1.6, .6, top=1)


def vent(k, u, v, h):
    m = k.m
    m.block('lead', u-2.6, v-2.6, 1, 5.2, 5.2, .8)
    m.tube('zinc', u, v, 1.4, 1.4, 1, h)
    m.tube('zinc', u, v, 2.9, .6, h, h+2.6)


def tank(k, u, v):
    """Cedar water tank on an iron trestle."""
    m = k.m
    for a in (-7, 6):
        for b in (-7, 6):
            m.block('iron', u+a, v+b, 1, 1.4, 1.4, 12)
    m.block('iron', u-8, v-7, 7, 16, 1, 1)
    m.block('iron', u+7, v-7, 7, 1, 14, 1)
    m.block('oak_dark', u-9, v-9, 13, 18, 18, 1.6)
    m.tube('oak', u, v, 9.6, 9.2, 14.6, 33, 20)
    for z in (17, 22, 27, 31.4):
        m.tube('iron', u, v, 10, 9.9, z, z+.9, 20)
    m.tube('lead', u, v, 11, .4, 33, 40, 20)
    m.block('zinc', u+9.4, v-1, 1, 1, 3, 32)


def washing(k, u, v0, v1):
    """Two posts, a line and the week's shirts."""
    m = k.m
    for v in (v0, v1):
        m.block('oak_dark', u, v, 1, 1.4, 1.4, 19)
        m.block('oak_dark', u-3, v, 18, 7.4, 1.4, 1.2)
    rng = k.rng('wash')
    for line in (-2, 3.4):
        m.block('linen', u+line, v0, 18.8, .4, v1-v0, .4)
        v = v0+3
        while v < v1-6:
            w = rng.choice((4, 5, 7))
            h = rng.uniform(6, 11)
            m.block(rng.choice(('linen', 'white', 'cream', 'goods_blue', 'rust')), u+line, v, 18.6-h, .5, w, h)
            v += w+1.4


def furnish(k, turned, build, *args):
    """Stand the furniture on the deck; `turned` shows it from the far side of the lot."""
    k.m.turned = turned
    build(k, *args)
    k.m.turned = False


def hut(k, u, v, w, d, h, cap='whitewash', wall=None):
    """A low brick box under a limewashed slab, as over stairs and tanks."""
    m, L = k.m, k.look
    wall = wall or ('brick_tan' if L.wall[:5] in ('board', 'ashla') else L.wall)
    m.block('lead', u-1, v-1, 0, w+2, d+2, 1.8)
    m.block(wall, u, v, 0, w, d, h)
    m.block('limestone', u-.8, v-.8, h-1.6, w+1.6, d+1.6, 1.4)
    m.block(cap, u-.4, v-.4, h-.2, w+.8, d+.8, 1.8, top=.8)


def pots(k, u, v, n, along='u', h=11):
    """A row of bent iron cowls."""
    for i in range(n):
        a, b = (u+7*i, v) if along == 'u' else (u, v+7*i)
        k.m.tube('zinc', a, b, 2.4, 2.4, 0, 1.6, 10)
        k.m.tube('lead', a, b, 1.7, 1.7, 1.6, h, 10)
        k.m.tube('zinc', a, b, 2.5, 2.1, h, h+3.4, 10)
        k.m.block('gloom', a+.4, b-2.7, h+.6, 1.6, .5, 1.8)


def terrace(k, ink, height=6):
    """A deck behind a low, broad stone kerb."""
    m = k.m
    deck(k, ink)
    stone = 'limestone' if k.column % 3 else 'pilaster'
    for u, v, w, d in ((0, 0, SIDE, 5), (SIDE-5, 5, 5, SIDE-5), (0, 5, 5, SIDE-5), (5, SIDE-5, SIDE-10, 5)):
        rear = u == 0 and v == 5 or v == SIDE-5
        m.block(stone, u, v, -3, w, d, 3.4 if rear else 3+height)
    # The far kerbs keep to the skyline of the lot, so their inner faces are laid as shade on the deck.
    m.block('lead', 5, 5, 1, 7, SIDE-10, .3)
    m.block('gravel', 12, SIDE-10, 1, SIDE-17, 5, .3)
    band(k, -3, 3+height, .8, stone)
    band(k, height-1.6, 1.8, 1.5, stone)
    band(k, -3, 1.6, 1.6, k.look.metal if k.look.metal not in ('cream', 'white') else 'bronze')


def paved(k, plan):
    """Blue-grey flags, with squat white-capped boxes and clay cowls by the walls."""
    terrace(k, 'flags', 5)
    a = 3*(plan % 3)
    hut(k, 13, 9+a, 17, 24, 13)
    hut(k, 72, 66-a, 15, 14, 12)
    chimney(k, 26, 40+a, 8, 8, 13, 1)
    pots(k, 68, 56-a, 2, 'v', 7)
    if plan % 4 == 1:
        bulkhead(k, 50, 26, 18, 16, 15)
    elif plan % 4 == 2:
        skylight(k, 44, 38, 24, 16, 3, 8)
    elif plan == 7:
        tank(k, 56, 34)
    elif plan % 4 == 3:
        washing(k, 52, 24, 60)


def shed(k, plan, turned=False):
    """A long top-lit workshop on the deck: a glazed ridge beside a gravelled slab, and rows of cowls."""
    terrace(k, 'pale_gravel' if plan % 2 == 0 else 'flags', 7)

    def build(k):
        m, L = k.m, k.look
        wall = L.wall if L.wall.startswith('brick') else 'brick_red'
        u, v, d, h = 27, 9, 78, 14
        # The slab half of the shed.
        m.block('lead', u-1, v-1, 0, 32, d+2, 1.6)
        m.block(wall, u, v, 0, 30, d, h)
        m.block('limestone', u-1, v-1, h, 32, d+2, 2)
        m.block('pale_gravel', u+1, v+1, h+2, 28, d-2, .5)
        # The glazed half: two panes of roof meeting in a raised ridge.
        g = 8
        m.block(wall, g, v, 0, u-g, d, 7)
        mid, top = g+11, 21
        for a, za, b, zb in ((g-1, 7, mid, top), (u, h+1, mid, top)):
            near, far = sorted((a, b))
            zn, zf = (za, zb) if a < b else (zb, za)
            m.poly('blue_light', ((near, v, zn), (far, v, zf), (far, v+d, zf), (near, v+d, zn)),
                   ((near, v), (far, v), (far, v+d), (near, v+d)))
            for i in range(12 if a < b else 10):
                y = v+i*(d-.8)/(11 if a < b else 9)
                m.poly('zinc', ((near, y, zn+.4), (far, y, zf+.4), (far, y+.8, zf+.4), (near, y+.8, zn+.4)), ((0, 0),)*4)
        m.poly(wall, ((g, v, 7), (u, v, 7), (u, v, h+1), (mid, v, top)), ((g, 7), (u, 7), (u, h+1), (mid, top)))
        m.poly(wall, ((u, v+d, 7), (g, v+d, 7), (mid, v+d, top), (u, v+d, h+1)), ((u, 7), (g, 7), (mid, top), (u, h+1)))
        for y in (v-.4, v+d*.5, v+d-.8):
            for a, za, b, zb in ((g-1, 7, mid, top), (u, h+1, mid, top)):
                near, far = sorted((a, b))
                zn, zf = (za, zb) if a < b else (zb, za)
                m.poly('limestone', ((near, y, zn+.8), (far, y, zf+.8), (far, y+1.6, zf+.8), (near, y+1.6, zn+.8)), ((0, 0),)*4)
        m.block('limestone', mid-.9, v-.6, top-.2, 1.8, d+1.2, 1.4)
        pots(k, 66, 14+4*(plan % 3), 3, 'v')
        pots(k, 80, 58+3*(plan % 2), 3, 'v')
        if plan % 4 == 3:
            hut(k, 70, 40, 14, 12, 12)
    furnish(k, turned, build)


def blocks(k, plan, turned=False):
    """Two brick huts on a slab: a long one under shingles, a short one with a wing under limewash."""
    terrace(k, 'flags' if plan % 3 else 'pale_gravel', 4)

    def build(k):
        m, L = k.m, k.look
        wall = L.wall if L.wall.startswith('brick') else 'brick_tan'
        s = LIGHT[L.slate]
        u, v, w, d, h = 10+3*(plan % 2), 9, 68, 25, 15
        m.block('lead', u-1, v-1, 0, w+2, d+2, 1.6)
        m.block(wall, u, v, 0, w, d, h)
        e, peak = 1.6, h+11
        a, b = (u+d*.45, v+d/2, peak), (u+w-d*.45, v+d/2, peak)
        c = [(u-e, v-e, h), (u+w+e, v-e, h), (u+w+e, v+d+e, h), (u-e, v+d+e, h)]
        m.slope(s, (c[0], c[1], b, a))
        m.slope(s+'_shade', (c[1], c[2], b))
        m.slope(s, (c[2], c[3], a, b))
        m.slope(s, (c[3], c[0], a))
        for p, q in ((c[0], a), (c[1], b), (c[2], b), (a, b)):
            rail(m, s, p, q, 1.2)
        x, y = 22+3*(plan % 2), 56
        hut(k, x, y, 15, 32, 14, 'whitewash', wall)
        hut(k, x+15, y+17, 30, 15, 14, 'whitewash', wall)
        pots(k, 84, 18+3*(plan % 4), 3, 'v', 9)
        if plan % 4 == 2:
            vent(k, 56, 50, 12)
        elif plan % 4 == 1:
            skylight(k, 52, 44, 24, 16, 3, 7)
        elif plan == 7:
            vent(k, 78, 66, 12)
    furnish(k, turned, build)


def gravel(k, plan, turned=False):
    """A pale gravelled roof with one low blue skylight in a timber frame and white-capped boxes."""
    terrace(k, 'pale_gravel', 5)

    def build(k):
        m = k.m
        u, v, w, d = 54+2*(plan % 2), 14+3*(plan % 3), 30, 34
        m.block('timber_dark', u-1.5, v-1.5, 0, w+3, d+3, 4)
        m.block('timber', u-1.5, v-1.5, 4, w+3, d+3, 1)
        m.block('blue_deep', u, v, 4.8, w, d, .6)
        for i in range(4):
            m.block('timber', u+(w-1)*i/3, v, 5.4, 1, d, .8)
        for i in range(5):
            m.block('timber', u, v+(d-1)*i/4, 5.4, w, 1, .8)
        hut(k, 66, 62, 20, 20, 12)
        hut(k, 14, 74, 14, 13, 12)
        if plan % 3:
            chimney(k, 60, 78, 6, 8, 12, 1)
        pots(k, 12, 20+4*(plan % 2), 3, 'v', 8)
        if plan % 4 == 1:
            hut(k, 30, 14, 14, 18, 11)
        elif plan % 4 == 2:
            vent(k, 34, 44, 13)
            vent(k, 42, 44, 13)
        elif plan == 7:
            tank(k, 34, 46)
    furnish(k, turned, build)


# The original skyline is pale: weathered shingles, not black slates.
LIGHT = {'slate': 'shingle', 'slate_blue': 'shingle_grey', 'tile': 'shingle_brown', 'copper': 'shingle_grey'}


def low(k, plan):
    """A shallow shingled hip over the whole lot, with a pair of clay pots by the far hips."""
    L, m = k.look, k.m
    eaves(k)
    s = LIGHT[L.slate]
    # Both ends of the ridge: a plain pyramid, or a ridge running back from the street or along it.
    a, b, z = (((48, 48), (48, 48), 34), ((48, 25), (48, 71), 22), ((48, 34), (48, 62), 28),
               ((36, 48), (60, 48), 33))[plan % 4]
    a, b = (*a, z), (*b, z)
    c = ((-1.5, -1.5, 1.4), (97.5, -1.5, 1.4), (97.5, 96, 1.4), (-.5, 96, 1.4))
    along = a[1] == b[1]
    m.slope(s, (c[0], c[1], b, a) if along and a != b else (c[0], c[1], a))
    m.slope(s+'_shade', (c[1], c[2], b) if along else (c[1], c[2], b, a))
    m.slope(s, (c[2], c[3], a, b) if along and a != b else (c[2], c[3], b))
    m.slope(s, (c[3], c[0], a) if along else (c[3], c[0], a, b))
    for p, q in ((c[0], a), (c[1], b if along else a), (a, b)):
        if p != q:
            rail(m, s, p, q, 2)
    if plan % 4 == 3:
        chimney_on(k, 66, 24, 9, 9, 28)
    # The same places at every address: the first picture bounds the skyline of the others.
    for u, v in ((2, 20), (3, 84), (3, 90)):
        m.tube('lead', u, v, 2.8, 2.2, 0, 3, 10)
        m.tube('oak_dark', u, v, 1.9, 1.7, 3, 9, 10)
        m.tube('bronze', u, v, 2.6, 2, 9, 11, 10)


def cheek_dormer(k, side, a, depth, wide, top):
    """A tall round-headed window standing in the slope, between brick cheeks under a small shingled gable."""
    L = k.look
    w = k.s if side else k.f
    wall = L.wall if L.wall.startswith('brick') else 'brick_red'
    s = LIGHT[L.slate]
    out = -.6
    back = -depth
    for p in (a, a+wide):
        w.quad(wall, ((p, out, 1), (p, back, 1), (p, back, top), (p, out, top)),
               ((0, 1), (depth, 1), (depth, top), (0, top)))
    for p, q in ((a, a+2.2), (a+wide-2.2, a+wide)):
        w.quad('timber', ((p, out, 1), (q, out, 1), (q, out, top), (p, out, top)))
    w.quad('timber_dark', ((a, -3.4, 1), (a+wide, -3.4, 1), (a+wide, -3.4, top+4), (a, -3.4, top+4)))
    x, g = a+3.4, wide-6.8
    w.quad('lamp', ((x, -3.3, 4), (x+g, -3.3, 4), (x+g, -3.3, top-4), (x, -3.3, top-4)))
    w.quad('glass', ((x, -3.2, 13), (x+g, -3.2, 13), (x+g, -3.2, top-1), (x, -3.2, top-1)))
    w.box('timber', x+g/2-.5, 3, 1, top-3, -2.4, -3.3)
    w.box('timber', a, 11.5, wide, 1.2, -2.4, -3.3)
    w.box('timber', a-.6, .4, wide+1.2, 2.4, 1.4, -3.3)
    arc = w.arc(a, top-3, wide, wide*.36, 8)
    peak = top+wide*.42
    for (p, y), (q, t) in zip(arc, arc[1:]):
        w.quad('timber', ((p, out, y), (q, out, t), (q, out, top+1+(peak-top)*(1-abs((q-a)/wide*2-1))),
                          (p, out, top+1+(peak-top)*(1-abs((p-a)/wide*2-1)))))
    for p, q in ((a-1.6, a+wide/2), (a+wide+1.6, a+wide/2)):
        w.quad(s, ((p, 1, top), (q, 1, peak+1.6), (q, back-9, peak+1.6), (p, back, top)),
               ((0, 0), (0, 9), (depth, 9), (depth, 0)))
        w.quad('timber_dark', ((p, 1, top-1.2), (q, 1, peak+.4), (q, 1, peak+1.6), (p, 1, top)))


def steep(k, plan):
    """A tall pale hip on sloping brick skirts, with round-headed dormers cut into the street side."""
    L, m = k.look, k.m
    wall = L.wall if L.wall.startswith('brick') else 'brick_red'
    s = LIGHT[L.slate]
    m.block('gloom', 6, 6, -3, 84, 84, 20)
    band(k, -3, 3, 2, L.trim)
    h, inset = 25, 9
    c = ((0, 0), (SIDE, 0), (SIDE, SIDE), (0, SIDE))
    i = ((inset, inset), (SIDE-inset, inset), (SIDE-inset, SIDE-inset), (inset, SIDE-inset))
    for n in range(4):
        j = (n+1) % 4
        length = SIDE
        m.poly(wall, ((*c[n], 0), (*c[j], 0), (*i[j], h), (*i[n], h)),
               ((0, 0), (length, 0), (length-inset, h+4), (inset, h+4)))
    lip = inset-2.4
    e = ((lip, lip), (SIDE-lip, lip), (SIDE-lip, SIDE-lip), (lip, SIDE-lip))
    peak = (48, 48, 64)
    for n in range(4):
        j = (n+1) % 4
        m.slope(s+'_shade' if n == 1 else s, ((*e[n], h-1.4), (*e[j], h-1.4), peak))
        if n < 3:
            rail(m, s, (*e[n], h-1.4), peak, 2)
    m.tube('zinc', 48, 48, 1.8, .5, 63, 67, 8)
    for a in ((20, 57), (17, 53), (24, 60), (38,))[plan % 4]:
        cheek_dormer(k, False, a, 14, 19, 24)
    if plan % 4 == 3:
        cheek_dormer(k, True, 38, 14, 19, 24)
    # The far side repeats the street side, so its gables stand up behind the eaves.
    m.turned = True
    for a in (20, 57):
        cheek_dormer(k, False, a, 14, 19, 24)
    m.turned = False
    if plan % 2:
        chimney(k, 70, 40, 8, 8, 50, 2)


def eaves(k):
    L = k.look
    k.m.block('gloom', 1, 1, -3, 94, 94, 3.4)
    band(k, -3, 2, 1.6, L.metal)
    band(k, -1, 2.4, 3, L.metal)
    k.m.block(L.metal, -.4, 0, -1, 99.4, 96.4, 2.2)


def dormer(k, side, a, d, z, wide=12, h=12):
    """A gabled dormer. `a` runs along the eaves and `d` is its distance in from the wall."""
    L = k.look
    w = k.s if side else k.f
    ink = L.trim if L.trim not in ('brownstone',) else 'cream'
    w.hole(a+2, z+2, wide-4, h-4, 0, 1.4, ink)
    w.close(ink, a, z, a+wide, z+h, -d)
    # The window sits in the plane of the dormer, behind the wall line.
    x, y, g, t = a+2, z+2, wide-4, h-4
    w.quad('glass', ((x, -d-1.2, y), (x+g, -d-1.2, y), (x+g, -d-1.2, y+t), (x, -d-1.2, y+t)))
    w.box(L.sash, x+g/2-.5, y, 1, t, -d-.2, -d-1.4)
    w.box(L.sash, x, y+t*.5-.5, g, 1, -d-.2, -d-1.4)
    peak = z+h+5
    w.quad(ink, ((a, -d, z+h), (a+wide, -d, z+h), (a+wide/2, -d, peak)))
    back = -d-h*1.15
    for p in (a, a+wide):
        w.quad('lead', ((p, -d, z), (p, back, z), (p, back, z+h), (p, -d, z+h)))
        w.quad('lead' if L.slate == 'copper' else L.slate, ((p+(1.4 if p > a else -1.4), -d+1.4, z+h-1), (a+wide/2, -d+1.4, peak+1),
                         (a+wide/2, back-6, peak+1), (p+(1.4 if p > a else -1.4), back-6, z+h-1)),
               ((0, 0), (0, 7), (18, 7), (18, 0)))
    w.box(L.trim, a-1, z+h-1.2, wide+2, 1.4, -d+1.2, -d)


def chimney_on(k, u, v, w, d, top):
    # Keep the pots under the skyline of the lot.
    limit = min(u+w/2, SIDE-v-d/2)
    chimney(k, u, v, w, d, min(top, limit-8), 2)


def rail(m, ink, p, q, wide=1.5):
    """A lead roll along a hip or ridge."""
    (u0, v0, z0), (u1, v1, z1) = p, q
    length = ((u1-u0)**2 + (v1-v0)**2)**.5 or 1
    nu, nv = -(v1-v0)/length*wide/2, (u1-u0)/length*wide/2
    for a in (-1, 1):
        m.poly(ink, ((u0+a*nu*1.6, v0+a*nv*1.6, z0+.1), (u1+a*nu*1.6, v1+a*nv*1.6, z1+.1), (u1, v1, z1+1.4), (u0, v0, z0+1.4)),
               ((0, 0), (length, 0), (length, 1), (0, 1)))


def gable(k):
    """Row house roof: one ridge along the terrace and a brick gable on the return."""
    L, m, s = k.look, k.m, k.s
    ridge, low = 64, 1.4
    eaves_front = -3
    band(k, -3, 3.6, 2.6, L.metal, walls=(k.f,))
    m.slope(L.slate, ((-1, eaves_front, low-2), (97.5, eaves_front, low-2), (97.5, 48, ridge), (-1, 48, ridge)))
    m.slope(L.slate, ((96, 96, -1), (-1, 96, -1), (-1, 48, ridge-.5), (96, 48, ridge-.5)))
    m.block(L.metal, -1, eaves_front-1.4, low-3.4, 98.5, 2, 2)
    s.hole(42, 14, 12, 17, 0 if L.head in ('flat', 'hood') else 3, 2.6, L.wall)
    rise = 0 if L.head in ('flat', 'hood') else 3
    glazing(k, s, 42, 14, 12, 17, rise, 1, ((.5, 1.5),), -2.6, L.sash, k.rng('gable'))
    gable_wall(k, s, ridge)
    s.box(L.trim, 40.5, 11.8, 15, 2.2, 2)
    s.box(L.trim, 40.5, 31+rise, 15, 2.8, 1)
    verge(k, s, ridge)
    rail(m, 'lead', (-1, 48, ridge), (97.5, 48, ridge), 2)
    if k.column % 2:
        for a in (20, 58):
            dormer(k, False, a, 9, 14, 15, 14)
    else:
        for a in (24, 64):
            # Flush roof lights.
            z0, z1 = 26, 40
            v0, v1 = (z0+2.4)*51/66-3, (z1+2.4)*51/66-3
            m.poly('zinc', ((a-1, v0-1, z0-.2), (a+11, v0-1, z0-.2), (a+11, v1+1, z1+2.4), (a-1, v1+1, z1+2.4)), ((0, 0),)*4)
            m.poly('skylight', ((a, v0, z0+1.2), (a+10, v0, z0+1.2), (a+10, v1, z1+1.6), (a, v1, z1+1.6)), ((a, 0), (a+10, 0), (a+10, 9), (a, 9)))
            m.poly('iron', ((a+4.6, v0, z0+1.5), (a+5.4, v0, z0+1.5), (a+5.4, v1, z1+1.9), (a+4.6, v1, z1+1.9)), ((0, 0),)*4)
    chimney(k, 3, 30, 9, 15, 62, 3)


def gable_wall(k, w, ridge, half=48):
    """A triangular wall with one opening, filled around the hole in slices."""
    x, z, wide, h, rise, depth, reveal = w.holes[0]
    ink = k.look.wall
    line = lambda a: ridge*(1-abs(a-half)/half)
    xs = sorted({0, half, 96, x, x+wide, *range(6, 96, 6)})
    top = z+h+rise
    for a, b in zip(xs, xs[1:]):
        inside = a >= x and b <= x+wide
        if not inside:
            w.quad(ink, ((a, 0, 0), (b, 0, 0), (b, 0, line(b)), (a, 0, line(a))))
        else:
            w.quad(ink, ((a, 0, 0), (b, 0, 0), (b, 0, z), (a, 0, z)))
            w.quad(ink, ((a, 0, top), (b, 0, top), (b, 0, line(b)), (a, 0, line(a))))
    # Close the arch and the reveals of the window itself.
    w.close(ink, x, z, x+wide, top)


def verge(k, w, ridge, d=2.4):
    ink = k.look.trim if k.look.trim != 'brownstone' else 'limestone'
    for a, b in ((-1, 48), (97, 48)):
        w.quad(ink, ((a, d, .4), (b, d, ridge+1.4), (b, d, ridge-3), (a, d, -4)))
        w.quad(ink, ((a, 0, .4), (a, d, .4), (b, d, ridge+1.4), (b, 0, ridge+1.4)))


def hall_roof(k):
    """Ridge running back from the street gable; courses of slate and a line of roof lights."""
    L, m, f = k.look, k.m, k.f
    eave, ridge = 82, 138
    line = lambda a: eave+(ridge-eave)*(1-abs(a-48)/48)
    # Street gable, stepped around the openings already collected by the walls.
    xs = sorted({0, 48, 96, *(x for h in f.holes for x in (h[0], h[0]+h[2])), *range(8, 96, 8)})
    for a, b in zip(xs, xs[1:]):
        spans = sorted((h[1], h[1]+h[3]+h[4]) for h in f.holes if h[0] < b and h[0]+h[2] > a)
        z = 0
        for low, high in spans:
            if low > z:
                f.quad(L.wall, ((a, 0, z), (b, 0, z), (b, 0, low), (a, 0, low)))
            z = high
        f.quad(L.wall, ((a, 0, z), (b, 0, z), (b, 0, line(b)), (a, 0, line(a))))
    for x, z, w, h, rise, depth, reveal in f.holes[:]:
        f.holes = [(x, z, w, h, rise, depth, reveal)]
        f.close(L.wall, x, z, x+w, z+h+rise)
    k.s.close(L.wall, 0, 0, 96, eave)
    m.slope(L.slate, ((97.5, -2, eave-1), (97.5, 97, eave-1), (48, 97, ridge+1), (48, -2, ridge+1)))
    m.slope(L.slate, ((-.5, 97, eave-1), (-.5, -2, eave-1), (48, -2, ridge+1), (48, 97, ridge+1)))
    ink = L.trim if L.trim != 'brownstone' else 'limestone'
    for a, b in ((-1, 48), (97, 48)):
        f.quad(ink, ((a, 2.2, eave-1), (b, 2.2, ridge+2.4), (b, 2.2, ridge-2.4), (a, 2.2, eave-6)))
        f.quad(ink, ((a, 0, eave-1), (a, 2.2, eave-1), (b, 2.2, ridge+2.4), (b, 0, ridge+2.4)))
    rail(m, 'lead', (48, 0, ridge+1), (48, 97, ridge+1), 2)
    k.s.box(L.metal, 0, eave-4, 96, 3.4, 3)
    m.block('gloom', 5, 6, 0, 86, 90, eave-2)
    # Roof lights on the long slope.
    for v in (18, 58):
        u0, u1 = 80, 64
        z0, z1 = (eave-1)+(97.5-u0)*(ridge+2-eave)/49.5, (eave-1)+(97.5-u1)*(ridge+2-eave)/49.5
        m.poly('zinc', ((u0+1, v-1, z0+.2), (u0+1, v+21, z0+.2), (u1-1, v+21, z1+1.4), (u1-1, v-1, z1+1.4)), ((0, 0),)*4)
        m.poly('skylight', ((u0, v, z0+1.4), (u0, v+20, z0+1.4), (u1, v+20, z1+1), (u1, v, z1+1)), ((0, 0), (20, 0), (20, 18), (0, 18)))
        for i in range(5):
            a = v+i*4.8
            m.poly('iron', ((u0, a, z0+1.9), (u0, a+.8, z0+1.9), (u1, a+.8, z1+1.5), (u1, a, z1+1.5)), ((0, 0),)*4)


def sawtooth(k, stacks=None):
    """Weaving-shed roof: glazed north lights and sheeted slopes; three stacks on request."""
    m = k.m
    deck(k, 'lead')
    coping(k, 6)
    n, pitch = 5, 17
    for i in range(n):
        # Sheeted slope with a glazed strip under the ridge; the steep back is out of sight.
        v = 6+i*pitch
        low, high = 2, 15
        at = lambda t: (v+13.5*t, low+(high-low)*t)
        for ink, t0, t1 in (('sheet', 0, .40), ('north_light', .40, .86), ('sheet', .86, 1)):
            (v0, z0), (v1, z1) = at(t0), at(t1)
            m.slope(ink, ((5, v0, z0), (91, v0, z0), (91, v1, z1), (5, v1, z1)))
        for j in range(23):
            u = 5+j*(86-.7)/22
            glazed = j % 2 == 0
            (v0, z0), (v1, z1) = at(0), at(1 if glazed else .40)
            m.poly('iron' if glazed else 'lead', ((u, v0, z0+.3), (u+.7, v0, z0+.3), (u+.7, v1, z1+.3), (u, v1, z1+.3)), ((0, 0),)*4)
        m.poly('gloom', ((91, v+pitch, low), (5, v+pitch, low), (5, v+13.5, high), (91, v+13.5, high)), ((0, 0),)*4)
        m.poly('brick_red', ((91, v, 0), (91, v+pitch, 0), (91, v+pitch, low), (91, v+13.5, high), (91, v, low)),
               ((v, 0), (v+pitch, 0), (v+pitch, low), (v+13.5, high), (v, low)))
        m.block('limestone', 4.6, v+13, high, 87, 1.2, 1.2)
    if not stacks:
        return
    for u, v in stacks:
        top = 106
        m.block('brick_red', u-11, v-11, 0, 22, 22, 9)
        m.block('limestone', u-11.6, v-11.6, 9, 23.2, 23.2, 1.6)
        m.tube('brick_orange', u, v, 9.4, 7.6, 10, top, 20)
        for z, r in ((26, 9.6), (62, 8.9)):
            m.tube('iron', u, v, r, r, z, z+1.2, 20)
        m.tube('limestone', u, v, 9.2, 9.2, top-9, top-6.5, 20)
        m.tube('brick_red', u, v, 8.4, 9.4, top-6.5, top, 20)
        m.tube('limestone', u, v, 10, 10, top, top+1.6, 20)
        m.tube('gloom', u, v, 6.8, 6.8, top+1.6, top+1.7, 20)
        m.block('iron', u-.7, v-9.6, 10, 1.4, 1, top-10)
