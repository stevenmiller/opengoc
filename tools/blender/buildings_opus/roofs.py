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


def flat(k, plan):
    """Eight arrangements of a flat roof behind its parapet."""
    deck(k, ('gravel', 'tar', 'gravel', 'lead')[plan % 4])
    coping(k)
    if plan == 0:
        skylight(k, 34, 30, 40, 22)
        chimney(k, 70, 66, 9, 15, 20, 2)
        vent(k, 26, 22, 11)
    elif plan == 1:
        tank(k, 60, 42)
        bulkhead(k, 26, 18)
        vent(k, 78, 74, 12)
    elif plan == 2:
        bulkhead(k, 52, 48)
        chimney(k, 30, 24, 15, 8, 20, 3)
        vent(k, 40, 60, 14)
        vent(k, 82, 26, 12)
    elif plan == 3:
        skylight(k, 26, 20, 26, 18)
        skylight(k, 58, 46, 26, 18)
        chimney(k, 66, 20, 8, 14, 22, 2)
    elif plan == 4:
        washing(k, 60, 22, 62)
        bulkhead(k, 26, 40)
        chimney(k, 76, 66, 9, 13, 16, 2)
    elif plan == 5:
        chimney(k, 34, 20, 9, 16, 24, 2)
        chimney(k, 72, 20, 9, 16, 30, 2)
        skylight(k, 40, 54, 36, 18)
    elif plan == 6:
        tank(k, 48, 34)
        skylight(k, 66, 58, 20, 16)
        chimney(k, 76, 20, 9, 14, 24, 2)
    else:
        bulkhead(k, 60, 24, 22, 20, 20)
        skylight(k, 26, 44, 26, 20)
        vent(k, 64, 62, 13)
        vent(k, 74, 62, 13)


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


def hip(k, plan):
    """Slate over the whole lot: hips, a mansard or a ridge, with stacks and dormers."""
    L, m = k.look, k.m
    eaves(k)
    s = L.slate
    if plan % 4 in (0, 2):
        # Hipped, with a short ridge parallel to the front.
        ridge = 12 if plan % 4 == 0 else 0
        z = 41
        a, b = (48-ridge, 50, z), (48+ridge, 50, z)
        c = ((-1.5, -1.5, 1.4), (97.5, -1.5, 1.4), (97.5, 96, 1.4), (-.5, 96, 1.4))
        m.slope(s, (c[0], c[1], b, a))
        m.slope(s, (c[1], c[2], b))
        m.slope(s, (c[2], c[3], a, b))
        m.slope(s, (c[3], c[0], a))
        for p, q in ((c[0], a), (c[1], b), (a, b)):
            rail(m, 'lead' if s != 'copper' else 'verdigris', p, q)
        if plan == 0:
            chimney_on(k, 30, 16, 8, 13, 25)
            chimney_on(k, 68, 26, 12, 8, 34)
        elif plan == 2:
            dormer(k, False, 34, 10, 11)
            dormer(k, True, 38, 10, 11)
            chimney_on(k, 72, 40, 8, 12, 40)
        elif plan == 4:
            chimney_on(k, 34, 24, 13, 8, 30)
            dormer(k, True, 40, 10, 11)
        else:
            dormer(k, False, 22, 9, 10)
            dormer(k, False, 56, 9, 10)
            chimney_on(k, 74, 34, 8, 13, 36)
        return
    # Mansard: a steep lower slope with dormers and a flat lead top.
    top, inset = 24, 11
    c = ((-1.5, -1.5), (97.5, -1.5), (97.5, 95.5), (.5, 95.5))
    i = ((inset, inset), (SIDE-inset, inset), (SIDE-inset, SIDE-inset), (inset, SIDE-inset))
    for n in range(4):
        j = (n+1) % 4
        m.slope(s, ((*c[n], 1.4), (*c[j], 1.4), (*i[j], top), (*i[n], top)))
        rail(m, 'lead', (*c[n], 1.4), (*i[n], top))
    m.block('lead', inset-1.4, inset-1.4, top, SIDE-2*inset+2.8, SIDE-2*inset+2.8, 1.8)
    m.block('tar' if plan % 8 == 1 else 'gravel', inset+1, inset+1, top+1.4, SIDE-2*inset-2, SIDE-2*inset-2, .7)
    for a in ((18, 42, 66) if plan % 8 in (1, 5) else (26, 58)):
        dormer(k, False, a, 1.5, 6.6, 12, 11)
    for a in (18, 48):
        dormer(k, True, a, 1.5, 6.6, 12, 11)
    if plan % 8 in (1, 3):
        m.lift += top
        skylight(k, 46, 34, 24, 16, 4, 10)
        m.lift -= top
        chimney_on(k, 40, 56, 9, 13, 36)
    else:
        chimney_on(k, 40, 26, 9, 14, 37)
        chimney_on(k, 72, 40, 8, 14, 46)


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
