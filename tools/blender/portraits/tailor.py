# SPDX-License-Identifier: GPL-3.0-or-later
"""Clothes and hats for the card portraits, one cell per garment.

A garment is named in words ('jacket navy', 'lady furcoat taupe', 'cap rust'); layout.py lists the
words for every choice in every costume, so the same pick wears the same thing as in the game. Each
is worn over the bare shoulders of bust.torso and is drawn in front of the head, so a man's collar
stays below the highest chin of the cast and a hat stays above the brows. Only the back of a brim is
drawn behind the head: brims.py cuts it from the finished photograph.
"""
from math import cos, exp, pi, sin, tau

if __package__:
    from .bust import CORNER, blend, combed, fall, grain, quilt, ramp, scalp, torso
    from .classic import INK, shade, smooth
    from .cast import Look
else:
    from bust import CORNER, blend, combed, fall, grain, quilt, ramp, scalp, torso
    from classic import INK, shade, smooth
    from cast import Look

CLOTH = {
    'black': '161618', 'navy': '181d42', 'brown': '7d5c42', 'maroon': '6b4538', 'grey': '78766d', 'white': 'f4f1e8', 'cream': 'e0dac8',
    'trench': 'a89a80', 'mustard': '938050', 'teal': '35595c', 'denim': '343763', 'pink': 'c39a86', 'tweed': '8c7c54', 'leather': '6e4227',
    'green': '46513a', 'blue': '3d4468', 'tan': '8f6b3c', 'charcoal': '4a4842', 'red': 'c81e20', 'taupe': '7d7566', 'straw': 'b7a572',
    'olive': '7c7a45', 'forest': '2f3a2c', 'yellow': 'c4a65c', 'gold': 'a08436', 'orange': 'd97a1f', 'sand': 'c9bb9c', 'rust': '7a3a20',
    'royal': '2438a8', 'purple': '4d2a5e', 'roll': '6e6c5e', 'turquoise': '6fb0aa', 'wine': '5f2028', 'garnet': '5a1214', 'umber': '4b3019',
    'linen': 'bdb6a0', 'leaf': '5f9c38',
}
# The game's small set wears some of the same clothes in other colours. These are only for the 64 px cards.
CLOTH.update({
    'fawn': 'c8a98a', 'stone': '998c7b', 'slate': '64625d', 'midnight': '1d1b3c', 'bark': '453f30', 'drab': '6d695c', 'oldgold': '7c6930',
    'steel': '55727c', 'lime': '8e9a52', 'khaki': '99804f', 'indigo': '2c2c7c', 'aqua': '8fcaca', 'brocade': '8a3a30', 'ochre': '8f6136',
    'cobalt': '1a1f86', 'bronze': '8c6e48', 'pearl': 'a39e96', 'ivory': 'e2e0c4', 'crimson': '8a171c',
    'hazel': '927a5c', 'soot': '2b2c26',
})
STRIPES = {'pinstripe': ('232228', '8d8a82'), 'redstripe': ('a13b38', 'd7b0a4')}
SLATE = '77756f'
TOP = 20.4  # the front of a man's collar: the longest chin of the cast ends here


def weave(name, rough=.09):
    """One colour of cloth with a little life in it, or a stripe, check or print."""
    if name in STRIPES:
        ground, line = STRIPES[name]

        def striped(x, y, z):
            return ground
        wide = name in ('awning', 'ticking')
        striped.column = lambda i: line if i % 4 < (2 if wide else 1) else ground
        striped.pitch = .82 if wide else .68
        return striped
    if name in CHECKS:
        ground, first, second = CHECKS[name]

        def check(x, y, z):
            u, v = (x+40) % 5.4 < 1.7, (z+9) % 5.4 < 1.7
            return second if u and v else first if u or v else ground
        return check
    if name in PRINTS:
        inks = PRINTS[name]

        def print_(x, y, z):
            return inks[int(2.99*(.5+.5*sin(1.5*x+1.2*sin(.8*z))*sin(1.35*z+.9*sin(.5*x))))]
        return print_
    colour = CLOTH[name]
    if name in ('white', 'cream'):
        rough = min(rough, .035)
    tones = [shade(colour, 1+rough*k) for k in (-1.4, -.5, .2, 1.1)]
    if name in ('tweed', 'denim', 'mustard', 'roll', 'olive'):
        tones = [shade(colour, t) for t in (.8, .93, 1.05, 1.17)]
    return lambda x, y, z: tones[int(3.99*grain(1.7*x+300, 1.7*z+90))]


CHECKS = {'plaid': ('4aa3b0', 'd8c552', 'c65a3a'), 'lumber': ('2a1a18', '8f2d24', 'b59a3c'), 'bluecheck': ('dfe6ec', '4f74b8', '2b3f86'),
          'redcheck': ('eee4dc', 'd2614d', 'b02f28'), 'tartan': ('26363a', '3f6146', '7d7a3a'), 'autumn': ('b08d3a', '25231d', '9a4a2c'), 'tealcheck': ('3f9fb4', '1d4287', 'bfe2e6'),
          'scarletcheck': ('c6342c', '781713', 'ecd9cf'), 'claret': ('39241f', '74302c', '6f6a2c')}
PRINTS = {'blueprint': ('e6eef2', '63a8d6', '2f62b4'), 'coralprint': ('f2e6de', 'e08468', 'c8402e'),
          'aquaprint': ('d3efec', '58c4ca', '248296'), 'vermilion': ('d9481f', 'e4702c', 'b42f18')}


class Fit:
    """The dress form: which height the shoulder reaches at x, and cloth laid on it."""
    def __init__(self, woman):
        self.woman = woman
        self.wide, self.chest = torso(woman)
        self.edge = 36.4 if woman else 42.6

    def shoulder(self, x):
        lo, hi = -6., 40.
        for _ in range(18):
            mid = (lo+hi)/2
            lo, hi = (mid, hi) if self.wide(mid) > abs(x) else (lo, mid)
        return lo

    def lay(self, m, ink, left, right, top=None, bottom=-3, lift=.9, folds=None, across=36, up=34, rise=.8):
        """Cloth from left(z) to right(z), up to `top(x)` or the shoulder."""
        rows = []
        if hasattr(ink, 'pitch'):
            across = max(4, round(abs(right(8)-left(8))/ink.pitch))
        for j in range(up+1):
            t = j/up
            row = []
            for i in range(across+1):
                s, z = i/across, 12
                for _ in range(4):
                    x = left(z) + (right(z)-left(z))*s
                    high = self.shoulder(x) + rise
                    high = min(high, top(x) if top else 33.4 if self.woman else 27)
                    z = bottom + max(0, high-bottom)*t
                x = left(z) + (right(z)-left(z))*s
                w = self.wide(z) + lift
                x = max(-w, min(w, x))
                extra = folds(x, z) if folds else 0
                row.append(self.chest(x, z, lift+extra))
            rows.append(row)
        quilt(m, rows, ink)

    def line(self, m, colour, points, radius, lift=1.4):
        m.cord(colour, [self.chest(x, z, lift) for x, z in points], radius)


def even(v):
    return lambda z: v


def creases(depth=.5, beat=.42, lean=.5):
    return lambda x, z: depth*sin(beat*(x*(1 if x > 0 else -1)+lean*z))*min(1, abs(x)/14)


# -------- men's shirts, jackets and coats

def neckband(low, wide=12.4, high=26.6, flat=5.4):
    return ramp([(-wide, high), (-flat, low), (flat, low), (wide, high)])


def shirt(m, f, name, collar=True):
    f.lay(m, weave(name, .03), even(-f.edge), even(f.edge), neckband(TOP), lift=.35)
    if collar:
        leaf = shade(CLOTH.get(name, 'eeeae0'), 1.04)
        for s in (-1, 1):
            wing = [[f.chest(s*x, z, 1.1+.5*k/6) for x, z in ((12.9-1.5*k/6, 27-2.6*k/6), (11.6-4.6*k/6, 25.4-6.6*k/6),
                                                             (9.6-8.2*k/6, 24.6-4.8*k/6))] for k in range(7)]
            m.patch([[(x, y-.3, z) for x, y, z in row] for row in wing], leaf)
            f.line(m, shade(leaf, .66), [(s*x, z) for x, z in ((12.2, 24.6), (9.6, 21.8), (6.4, 17.7), (3.6, 18.6), (1.3, 20))], .24, 1.9)


def tie(m, f, name):
    colour = CLOTH[name]
    rows = [[f.chest(w*k/4, z, 1.7+.8*(1-(k/4)**2)) for k in range(-4, 5)]
            for z, w in ((-3, 3.4), (4, 3.1), (10, 2.6), (15, 2), (17.4, 1.7))]
    m.patch(rows, colour)
    x, y, z = f.chest(0, 18.6, 2)
    m.loft(shade(colour, 1.12), [(z-1.9, .1, .1, y), (z-1.7, 1.7, 1, y), (z+.8, 2.6, 1.3, y), (z+1.5, 2.4, 1, y), (z+1.6, .1, .1, y)], None, 20)


def bow(m, f, name, z=18.4):
    colour = CLOTH[name]
    for s in (-1, 1):
        m.patch([[f.chest(s*x, z+h*k/3, 2.2+.5*(1-(k/3)**2)) for k in range(-3, 4)]
                 for x, h in ((.8, 1.1), (3, 2), (5.6, 2.8), (6.6, 2.6))], colour)
        f.line(m, shade(colour, .5), [(s*1.6, z), (s*4.6, z+.4)], .22, 2.9)
    x, y, z = f.chest(0, z, 2.8)
    m.bead(shade(colour, 1.2), x, y, z, 1.4, .8, 1.5)


OPEN = ramp([(-3, 7), (6, 8.2), (17, 11.2), (24, 13.2), (27, 13.6)])
WIDE = ramp([(-3, 11.4), (6, 12.2), (17, 14), (25, 15.4), (28, 15.6)])
SIDE = ramp([(-3, 12), (30, 13.2)])


def jacket(m, f, name, gap=OPEN, facing=None, lift=1.7, collar=True, folds=None):
    ink = weave(name)
    for s in (-1, 1):
        def x(fn, s=s):
            return lambda z: s*fn(z)
        f.lay(m, ink, x(gap), even(s*f.edge), lift=lift, folds=folds or creases())
        # The sleeve seam, and the front edge throwing a shadow on what is under it.
        dark = shade(CLOTH.get(name, STRIPES.get(name, ('303030',))[0]), .55)
        f.line(m, dark, [(s*31.4, 19), (s*30.6, 10), (s*31, -3)], .3, lift+.1)
        f.line(m, dark, [(s*gap(z), z) for z in (-3, 5, 12, 19, 24)], .36, lift+.2)
        if collar:
            lapel(m, f, facing or name, gap, s, lift)


def lapel(m, f, name, gap, s, lift, width=6.4):
    ink = weave(name)
    wide = ramp([(-3, .6), (3, 2.6), (15.6, width), (16, width-2.4), (17.2, width-1.6), (22, 4.2), (27, 2.6)])
    f.lay(m, ink, lambda z: s*(gap(z)-.2), lambda z: s*(gap(z)+wide(z)), lift=lift+.9, across=8, up=44, rise=1.2)
    dark = shade(CLOTH.get(name, STRIPES.get(name, ('303030',))[0]), .45)
    f.line(m, dark, [(s*(gap(z)+wide(z)), z) for z in (-3, 3, 9, 15.6, 16, 17.2, 22)], .3, lift+.9)


def coat(m, f, name):
    """An overcoat, worn open over the jacket."""
    folds = (lambda x, z: 1.1*sin(.62*abs(x)+.4*z)*min(1, max(0, abs(x)-14)/8)) if name == 'trench' else creases(.6, .3)
    jacket(m, f, name, WIDE, 'black' if name in ('mustard', 'black') else name, 2.9, folds=folds)
    if name == 'trench':
        for s in (-1, 1):
            f.line(m, shade(CLOTH[name], .6), [(s*20, 22), (s*27, 13), (s*33, 9)], .42, 3.6)


# How far each man holds his camera to the side of the first one: large card, small card.
HELD = {'black': (0, 0), 'trench': (-5, -2.5), 'brown': (-1, -1.2), 'mustard': (2, -3.8)}


def camera(m, f, name, brass=False):
    """A press photographer's folding camera, big and close, running out of the bottom of the picture.

    On the large cards it is tilted, its black bellows drawn down to the lens at the right. The small
    cards have another one, in brass, held upright."""
    if brass:
        corner, along, up, wide, tall = (-2.5, 20.9), (1, 0), (0, 1), 26.2, 31
        lens, stand, girth = (17.4, 5), 5.2, 6
        frame, edge, folds = 'a86c3e', 'd0a078', ('8f6c1e', '6a5118', '7d5f1c', '54400f')
        rim, barrel, glass, gleam = 'a07c26', '30240f', '45434f', '7f8596'
    else:
        corner, along, up, wide, tall = (-3.8, 17.2), (.865, .5), (-.363, .932), 22, 28
        lens, stand, girth = (22.2, 6), 4.5, 5.4
        frame, edge, folds = '58310f', '683d12', ('66625c', '3a3835', '3b3838', '1d1b1b')
        rim, barrel, glass, gleam = '33211d', '161417', '131619', '56606a'
    left = HELD[name][brass]
    middle = [corner[i]+along[i]*wide/2-up[i]*tall/2 for i in (0, 1)]

    def at(u, v, out):  # u along the body, v up it, and out along the bellows (1 is the lens)
        x, z = (middle[i]+u*along[i]+v*up[i]+out*(lens[i]-middle[i]) for i in (0, 1))
        return left+x, -27-15*out, z

    def ring(a, b, out):
        return [at(u, v, out) for u, v in ((-a, b), (a, b), (a, -b), (-a, -b))]

    def wall(near, far, colours):  # top, right, bottom, left
        for k in range(4):
            m.patch([[near[k], near[(k+1) % 4]], [far[k], far[(k+1) % 4]]], colours[k])
    w, h = wide/2, tall/2
    wall(ring(w, h, 0), ring(w, h, -.3), (edge, frame, frame, shade(frame, .6)))
    wall(ring(w, h, 0), ring(w-1, h-1, .05), (edge, frame, frame, frame))
    wall(ring(w-1, h-1, .05), ring(w-2.3, h-2.3, 0), (shade(frame, .75),)*4)
    # The bed that carries the lens lies open in front of the body.
    bed = [at(u, v, out) for u, v, out in ((-w+2, -h+1, 0), (w, -h+1, 0), (w, -h+1, 1.5), (-w+2, -h+1, 1.5))]
    m.patch([[bed[0], bed[1]], [bed[3], bed[2]]], frame)
    low = at(w, -h-1.4, 0), at(w, -h-1.4, 1.5)
    m.patch([[bed[1], bed[2]], [low[0], low[1]]], shade(frame, .8))
    # Pleats: every other ring is drawn in.
    pleats = 14
    rings = []
    for k in range(pleats+1):
        t = k/pleats
        rings.append(ring(*(q-2.3+(stand-q+2.3)*t-(.75 if k % 2 else 0) for q in (w, h)), .02+.9*t))
    for k in range(pleats):
        wall(rings[k], rings[k+1], [shade(c, (1.1 if k % 2 else .78)*(1.3-.75*k/pleats)) for c in (folds[0], folds[2], folds[3], folds[1])])
    front = ring(stand, stand, .95)
    m.patch([[front[0], front[1]], [front[3], front[2]]], folds[2])
    x, y, z = at(0, 0, 1)
    for r, colour, d in ((girth, rim, 0), (girth-.8, barrel, .8), (girth-1.9, glass, 1.5)):
        m.bead(colour, x, y-d, z, r, 1.2, r)
    for u, v, r in ((-1.1, 1.3, .7), (1, -1.2, .4)):
        m.bead(gleam, x+u, y-2.8, z+v, r, .4, r)


def opened(m, f, name, loose=False):
    """A soft shirt open at the neck, its collar standing; sometimes a tie pulled down."""
    ink = weave(name, .05)
    vee = ramp([(-3, .2), (3, .8), (12, 4.6), (20, 8), (27, 11)])
    colour = CLOTH.get(name) or CHECKS[name][0]
    for s in (-1, 1):
        f.lay(m, ink, lambda z, s=s: s*vee(z), even(s*f.edge), lift=.6, folds=creases(.35))
        leaf = [[f.chest(s*(vee(z)+w*q), z+2.2*q*(1-q)+(2.2*q if z > 20 else 0), 1.4+.9*sin(pi*q)) for q in (0, .33, .66, 1)]
                for z, w in ((6, .4), (10, 2.8), (14, 5), (18, 5.4), (22, 4.4), (26, 2.8))]
        quilt(m, leaf, ink)
        f.line(m, shade(colour, .6), [(s*(vee(z)+w), z) for z, w in ((6, .4), (10, 2.8), (14, 5), (18, 5.4), (22, 5))], .3, 1.6)
    if loose:
        for s in (-1, 1):
            f.line(m, CLOTH['black'], [(s*1, 7.4), (s*4.4, 12.6), (s*8.4, 19)], [1.1, .8, .6], 2.2)
        rows = [[f.chest(w*k/3, z, 2.4) for k in range(-3, 4)] for z, w in ((-3, 2.6), (4, 2), (7.6, 1.7))]
        m.patch(rows, CLOTH['black'])


def crew(m, f, name, high=False, rib=True):
    low = 21.2 if high else 17
    f.lay(m, weave(name, .05), even(-f.edge), even(f.edge), neckband(low, 12.8, 27.4 if high else 24, 5), lift=.6, folds=creases(.35))
    if rib:
        path = [(x, neckband(low, 12.8, 27.4 if high else 24, 5)(x)-.7) for x in range(-12, 13, 2)]
        f.line(m, shade(CLOTH[name], 1.25 if name == 'black' else .84), path, .8, 1)


def vest(m, f):
    ink = weave('white', .04)
    f.lay(m, ink, even(-21.5), even(21.5), ramp([(-21.5, 21), (-15.5, 23.4), (-10, 9), (0, 5), (10, 9), (15.5, 23.4), (21.5, 21)]), lift=.6)


def dungarees(m, f):
    ink = weave('denim')
    f.lay(m, ink, even(-21), even(21), even(6.6), lift=1.6)
    for s in (-1, 1):
        f.lay(m, ink, even(s*18.6), even(s*23.6), lift=1.9, across=6)
        x, y, z = f.chest(s*20.8, 6.6, 2.6)
        m.bead('c9b06a', x, y, z, 1.2, .6, 1.2)
    f.line(m, shade(CLOTH['denim'], 1.5), [(-20.6, 6), (0, 6), (20.6, 6)], .24, 1.9)


def sheepskin(m, f):
    jacket(m, f, 'leather', ramp([(-3, 3), (14, 9), (27, 14.4)]), collar=False, lift=2)
    for s in (-1, 1):
        path = [f.chest(s*x, z, 2.6) for x, z in ((1.8, -4), (5.4, 4), (9.8, 12), (14.6, 20))]
        depth = path[-1][1]
        path += [(s*x, depth+back, z) for x, back, z in ((18.2, .6, 26), (19, 1.6, 31.6), (18, 3, 34.6), (15.6, 5, 37))]
        fleece(m, path, [2.4, 3, 3.6, 4.1, 4.3, 4.2, 3.6, 2.2], ('9a8f6c', 'b0a47e', 'c2b792', '8a7e5a'))


def fleece(m, path, girth, tones, rough=.24, closed=False):
    """A roll of fur or wool: a thick cord whose surface and colour never settle."""
    fine = list(smooth([tuple(p) for p in path], 6))
    radius = [a+(b-a)*k/6 for a, b in zip(girth, girth[1:]) for k in range(6)] + [girth[-1]]
    rows = []
    for i, (p, r) in enumerate(zip(fine, radius)):
        q, o = fine[min(i+1, len(fine)-1)], fine[max(i-1, 0)]
        dx, dz = q[0]-o[0], q[2]-o[2]
        n = max(1e-6, (dx*dx+dz*dz)**.5)
        rows.append([(p[0]+r*k*cos(t)*dz/n, p[1]-r*k*sin(t), p[2]-r*k*cos(t)*dx/n) for t, k in
                     ((tau*j/18, 1+rough*(grain(i, j)-.5)) for j in range(18))])
    quilt(m, rows, lambda x, y, z: tones[int(3.99*grain(1.3*x+200, 1.3*z+60))], True)


def sweater(m, f):
    crew(m, f, 'roll', rib=False)
    line = neckband(20.2, 12.8, 27.2, 5)
    rows = [[(x, y, line(x)+h-5) for x, y, _ in (f.chest(12.9*sin(pi*(j/44-.5)), 24, 1.5+1.1*sin(pi*h/5.4)) for j in range(45))]
            for h in (0, .9, 1.8, 2.7, 3.6, 4.5, 5.2)]

    def rib(x, y, z):
        return CLOTH['roll']
    rib.column = lambda i: shade(CLOTH['roll'], (.72, 1.12, 1.24)[i % 3])
    quilt(m, rows, rib)


def crewcoat(m, f, name, under='black'):
    crew(m, f, under, True)
    jacket(m, f, name, ramp([(-3, 6), (12, 9.4), (27, 14)]), lift=1.8)


def cleric(m, f):
    f.lay(m, weave('charcoal', .12), even(-f.edge), even(f.edge), neckband(TOP), lift=.5)
    jacket(m, f, 'black', ramp([(-3, 9.4), (27, 13.4)]), lift=1.6)
    tab(m, f)


def tab(m, f):
    m.patch([[f.chest(x, z, 1.8) for x in (-4.4, -2, 0, 2, 4.4)] for z in (13.8, 17, 20.2)], 'f4f0e8')


def cassock(m, f, name, white=True, stole=None):
    f.lay(m, weave(name, .06), even(-f.edge), even(f.edge), neckband(TOP+.6, 13, 27.4), lift=1, folds=creases(.7, .5))
    path = [(x, neckband(TOP+.6, 13, 27.4)(x)-.8) for x in range(-12, 13, 2)]
    f.line(m, shade(CLOTH[name], 1.35 if name == 'black' else .7), path, .7)
    if stole:
        for s in (-1, 1):
            if stole != name:
                f.lay(m, weave(stole, .06), lambda z, s=s: s*13.2, even(s*f.edge), lift=2.8, folds=creases(.5), rise=1.6)
            f.lay(m, weave('gold', .2), even(s*16.6), even(s*27), lift=3.7, across=10, rise=2)
            for x in (16.6, 27):
                f.line(m, CLOTH['purple'] if stole == 'white' else CLOTH['cream'], [(s*x, z) for z in (-3, 6, 14, f.shoulder(x)+1)], .6, 3.9)
    if white:
        tab(m, f)


def apron(m, f, words):
    name, neck, *bib = words
    if neck != 'plain':
        f.lay(m, weave(name, .04), even(-f.edge), even(f.edge), neckband(TOP), lift=.35, folds=creases(.4))
    if name in ('white', 'awning', 'ticking'):
        for s in (-1, 1):
            f.line(m, 'd8d2c6', [(s*x, z) for x, z in ((12.4, 25), (7, 18.4), (1.4, 20))], [1, 1.2, .4], 1)
    if neck == 'tie':
        tie(m, f, 'black')
    else:
        bow(m, f, neck)
    if bib:
        ink = weave(bib[0], .16)
        f.lay(m, ink, even(-23), even(23), ramp([(-23, 21), (-17, 20.4), (-13, 8.6), (0, 6), (13, 8.6), (17, 20.4), (23, 21)]), lift=1.7)


STRIPES.update(awning=('efe9df', 'c23b34'), ticking=('e9ebec', '2f5a9c'))


def dinner(m, f, words):
    """Evening dress: the jacket, then what is under it if it is not the picked shirt."""
    name, *more = words
    if 'blackshirt' in more:
        crew(m, f, 'black', True, rib=False)
        for s in (-1, 1):
            f.line(m, '4a474c', [(s*x, z) for x, z in ((12, 24.6), (6.6, 17.6), (1.2, 20))], .3, 1.3)
        if 'whitetie' in more:
            tie(m, f, 'white')
    gap = ramp([(-3, 7.6), (12, 10.4), (27, 13.4)])
    if 'shawl' in more:
        # A white shawl facing as broad as the shirt front.
        jacket(m, f, name, gap, collar=False)
        for s in (-1, 1):
            f.lay(m, weave('brocade', .3) if 'brocade' in more else weave('white', .04), lambda z, s=s: s*(gap(z)+.6), lambda z, s=s: s*(gap(z)+ramp([(-3, 11), (16, 9), (27, 3)])(z)),
                  lift=2.7, across=10, rise=1.3)
    else:
        jacket(m, f, name, gap)


def tunic(m, f):
    """A patrolman's coat buttoned to the neck: stand collar, shield, and the strap from his right shoulder."""
    f.lay(m, weave('navy', .12), even(-f.edge), even(f.edge), neckband(TOP+.4, 13.4, 26.6), lift=1.2, folds=creases(.7))
    dark, brass = shade(CLOTH['navy'], .45), 'd8aa52'
    f.line(m, dark, [(x, neckband(TOP+.4, 13.4, 26.6)(x)-3.6) for x in range(-13, 14, 2)], .4)
    f.line(m, dark, [(0, -3), (0, 8), (0, 16.8)], .32)
    for z in (1.6, 8.6, 15):
        m.bead(brass, *f.chest(2, z, 1.8), 1.1, .8, 1.1)
    for s in (-1, 1):
        m.bead(brass, *f.chest(s*7.6, 19.6, 2), 1.7, .7, 1.2)
        f.line(m, shade(CLOTH['navy'], 1.25), [(s*19, 21), (s*27, 17.4), (s*35, 15.2)], 1.3, 1.6)
    rows = [[f.chest(x+w, z+.5*w, 2.4) for w in (-2.8, 0, 2.8)] for x, z in ((-31, 17), (-25, 10), (-18, 3), (-12, -4))]
    m.patch(rows, '5a4638')
    x, y, z = f.chest(21, 6.4, 2.2)
    m.bead(brass, x, y, z, 4, 1.2, 4.6)
    m.bead('fff0c0', x+.8, y-1.2, z+1.2, 1.5, .5, 1.8)


def beard(m, f, kind):
    """The long grey beard and side hair that belong to two of the clergy costumes."""
    look = Look((), 'cc9e72', (), (), ())
    tones = ('8d8b86', 'a9a7a1', 'c4c2bb', '73716c')
    scalp(m, look, '9b9993', ramp([(-15.7, 45), (-14.6, 57), (-11, 63.4), (11, 63.4), (14.6, 57), (15.7, 45)]), 1.5, .3, front=True)

    def grey(x, y, z):
        return tones[int(3.99*(.7*grain(1.5*x+.35*sin(.5*z)+200) + .3*grain(x+90, .4*z)))]
    for k, s in enumerate((-1, 1)):
        fall(m, look, s, grey, 62, 16 if kind == 'long' else 21, ramp([(20, 11.6), (40, 14.2), (62, 12)]),
             ramp([(16, 16), (24, 19), (44, 20), (62, 13)]), wave=.6, beat=.5, phase=k)
    # Whiskers from the cheekbones down past the collar, open at the mouth.
    rows = []
    for i in range(46):
        t = i/45
        row = []
        for j in range(49):
            u = j/24-1
            top = 36.6 + 7.4*abs(u)**2.6
            low = 3 + 15*abs(u)**2.4
            z = low + (top-low)*t
            x = u*(15.2-5.4*(1-t)**1.6)
            lip = 1.9*exp(-(x/3.4)**2-((z-33.6)/1.25)**2)
            row.append((x, -23.5+.036*x*x-2.4*sin(pi*t)+.5*sin(2.1*x+.8*sin(.4*z))+4.6*lip, z))
        rows.append(row)
    mouth = shade(look.skin, .62)
    quilt(m, rows, lambda x, y, z: mouth if (x/3.6)**2+((z-33.6)/1)**2 < 1 else grey(x, y, z))


def shawl(m, f):
    cassock(m, f, 'black', False)
    for s in (-1, 1):
        def ink(x, y, z):
            q = (abs(x)-.12*z) % 9
            return CLOTH['royal'] if q < 1.3 else '6f8fd0' if 2.2 < q < 2.9 else 'e9e5db'
        f.lay(m, ink, lambda z, s=s: s*(11+.12*z), lambda z, s=s: s*(28+.1*z), lift=2.2, folds=creases(.5))


def robe(m, f):
    """A monk's saffron robe from one shoulder, over red, and a shaven crown."""
    look = Look((), 'cea073', (), (), ())
    scalp(m, look, '000000', ramp([(-15.8, 45), (-14.9, 55), (-13, 58.6), (13, 58.6), (14.9, 55), (15.8, 45)]), .95, ruffle=0, square=1, front=True)
    # The same skin as the men who can be dealt this costume, not hair.
    slots = {name: slot for name, slot in m.materials.items()}
    for name, slot in slots.items():
        m.materials.pop(name)
        m.materials[shade(look.skin, .97+.012*slot)] = slot
    f.lay(m, weave('red', .1), even(-f.edge), lambda z: 4-.5*z, ramp([(-42, 17), (-22, 23), (-4, 12), (8, 0)]), lift=1.2, folds=creases(1, .8))
    tones = ('9c4f12', 'c26a1a', 'd9822a', 'e79a42')

    def pleat(x, z):
        return .5+.5*sin(.78*(z-.36*x)+.5*sin(.2*x))
    f.lay(m, lambda x, y, z: tones[int(3.99*pleat(x, z))], lambda z: -16+1.15*z, even(f.edge),
          ramp([(-20, 3), (-8, 8), (6, 17), (13, 25), (42, 30)]), lift=2, folds=lambda x, z: 1.5*pleat(x, z), up=60)


# -------- women's dresses, blouses and coats

def scoop(m, f, name):
    ink = weave(name, .07)
    curve = ramp([(-30, 25.6), (-23, 23.4), (-15, 13.4), (-7, 7.6), (0, 6), (7, 7.6), (15, 13.4), (23, 23.4), (30, 25.6)])
    f.lay(m, ink, even(-f.edge), even(f.edge), curve, lift=.8, folds=creases(.6, .7))
    trim = 'cream' if name == 'black' else 'black'
    if name != 'black':
        f.line(m, CLOTH[trim], [(x, curve(x)-.4) for x in range(-23, 24, 2)], .85, 1.2)
    for s in (-1, 1):
        f.line(m, shade(CLOTH[name], .5), [(s*25, 23), (s*25.4, 12), (s*25, -3)], .4, 1)


def camisole(m, f):
    ink = weave('cream', .05)
    curve = ramp([(-24.6, 25), (-20.6, 24.4), (-14, 12.4), (-7, 7.4), (0, 6), (7, 7.4), (14, 12.4), (20.6, 24.4), (24.6, 25)])
    f.lay(m, ink, even(-24.4), even(24.4), curve, lift=.9, folds=creases(.4, .7))
    f.line(m, CLOTH['black'], [(x, curve(x)-.4) for x in range(-20, 21, 2)], 1.05, 1.3)
    for s in (-1, 1):
        f.line(m, CLOTH['black'], [(s*24.2, z) for z in (-3, 6, 14, 24)], .5, 1.2)


def vee(m, f, words):
    name, *more = words
    curve = ramp([(-22, 26), (-12.4, 25.4), (-9.4, 23), (0, 8), (9.4, 23), (12.4, 25.4), (22, 26)])
    f.lay(m, weave(name, .07), even(-f.edge), even(f.edge), curve, lift=.8, folds=creases(.7, .6))
    f.line(m, shade(CLOTH[name], .66), [(-11, 25), (-9.4, 23), (0, 8), (9.4, 23), (11, 25)], .5, 1.2)
    if 'flower' in more:
        x, y, z = f.chest(17, 17, 2.4)
        for k in range(7):
            m.bead(shade('5a3a3c', .8+.1*(k % 3)), x+2.4*cos(tau*k/7), y, z+2.4*sin(tau*k/7), 1.9, .8, 1.9)
        m.bead('b9925a', x, y-1, z, 1.2, .6, 1.2)


def blouse(m, f, words):
    """High at the neck; ruffle, bow, print, braces or bodice on top."""
    name, *more = words
    ink = weave(name, .035)
    top = ramp([(-8.8, 34), (-6, 32), (0, 31), (6, 32), (8.8, 34)])
    f.lay(m, ink, even(-f.edge), even(f.edge), top, lift=.8, folds=creases(.6, .55), rise=1.4)
    colour = CLOTH.get(name) or (CHECKS.get(name) or PRINTS.get(name))[0]
    for s in (-1, 1):
        f.line(m, shade(colour, .68), [(s*26, 24), (s*25, 14), (s*25.4, -3)], .45, 1.1)
    if 'ruffle' in more:
        for z, r in ((30.4, .95), (28.4, .8)):
            path = [(9.7*sin(pi*(k/26-.5)), -9.8*cos(pi*(k/26-.5))-.6+.6*(k % 2), z+.5*(k % 2)+.13*abs(k-13)) for k in range(27)]
            m.cord(shade(colour, .84 if z > 29 else .98), path, r)
    elif 'collar' in more:
        for s in (-1, 1):
            m.patch([[f.chest(s*x, z, 1.8) for x, z in ((8.6, 32), (1, 28))], [f.chest(s*x, z, 2) for x, z in ((12, 26), (3.4, 22.4))]],
                    shade(colour, 1.03))
            f.line(m, shade(colour, .6), [(s*12, 26), (s*3.4, 22.4), (s*1, 28)], .28, 2.3)
    if 'braces' in more:
        for s in (-1, 1):
            f.lay(m, weave('black'), even(s*16), even(s*21.6), lift=1.7, across=6)
    if 'bodice' in more:
        f.lay(m, weave('black'), even(-24.8), even(24.8), ramp([(-24.8, 14.4), (-10, 15), (0, 11), (10, 15), (24.8, 14.4)]), lift=1.7)
        f.line(m, CLOTH['black'], [(x, 30+.02*x*x) for x in range(-8, 9, 2)], .8, 1.6)
    ribbon = 'red' if 'redbow' in more else 'leaf' if 'greenbow' in more else 'black' if 'bow' in more else None
    if ribbon:
        for s in (-1, 1):
            f.line(m, CLOTH[ribbon], [(s*.4, 24), (s*3, 26.6), (s*5, 24.4), (s*3.6, 21.6), (s*.4, 23.6)], .62, 2.4)
            f.line(m, CLOTH[ribbon], [(s*.4, 23), (s*1.3, 15), (s*2.1, 6)], .55, 2.4)
        m.bead(CLOTH[ribbon], *f.chest(0, 23.6, 3), 1.2, .8, 1.3)
    if 'piped' in more:
        f.line(m, 'e6e2d8', [(x, 30.4+.02*x*x) for x in range(-8, 9, 2)], .75, 1.8)
        f.line(m, 'e6e2d8', [(2, 30), (2, 22), (12, 18.6), (15, 8), (16, -3)], .7, 1.9)


def shell(m, f, name):
    """A plain sleeveless top, round at the neck."""
    curve = ramp([(-24.6, 25), (-20.6, 25.4), (-11, 24), (-6, 20.6), (0, 19.4), (6, 20.6), (11, 24), (20.6, 25.4), (24.6, 25)])
    f.lay(m, weave(name, .04), even(-24.4), even(24.4), curve, lift=.9, folds=creases(.4, .7))
    f.line(m, shade(CLOTH[name], .72), [(x, curve(x)-.4) for x in range(-20, 21, 2)], .4, 1.2)


def bolero(m, f, name):
    gap = ramp([(-3, 12), (10, 10.4), (22, 9.4), (32, 9)])
    jacket(m, f, name, gap, lift=1.8, collar=name not in ('grey',))


def standcoat(m, f, words):
    """A straight coat whose collar stands at the back of the neck."""
    name, *trim = words
    gap = ramp([(-3, 12.4), (10, 11.4), (24, 11), (34, 11)])
    jacket(m, f, name, gap, lift=2.4, collar=False)
    edge = trim[0] if trim else name
    for s in (-1, 1):
        rows = [[(s*x, y, z) for x, y in ((9.4-.2*k, 3), (10.8, -4), (12.2, -8.6), (13.4+.4*(1-k), -6))] for k, z in ((0, 23), (.5, 29), (1, 36.4))]
        quilt(m, rows, weave(edge))
        f.lay(m, weave(edge), lambda z, s=s: s*(gap(z)-.3), lambda z, s=s: s*(gap(z)+2.7), lift=3.1, across=5, rise=1)
        f.line(m, shade(CLOTH[edge], .5), [(s*(gap(z)+2.7), z) for z in (-3, 8, 18, 25)], .3, 3.2)


def furcoat(m, f, words):
    name, fur = words
    jacket(m, f, name, ramp([(-3, 6.4), (24, 11), (34, 12)]), lift=2.4, collar=False)
    base = {'white': 'dcdad4', 'black': '2c2a2e', 'taupe': '776f5f'}[fur]
    tones = tuple(shade(base, t) for t in ((.7, .9, 1.1, 1.35) if fur != 'white' else (.84, .95, 1.03, 1.12)))
    for s in (-1, 1):
        path = [f.chest(s*x, z, 3) for x, z in ((7, -4), (8.4, 6), (10.6, 15), (13, 23))] + [(s*14.6, -10, 30), (s*13.6, -6, 35.4)]
        fleece(m, path, [2.9, 3.2, 3.7, 4.2, 4.1, 2.1], tones, .3)


def cape(m, f, name):
    jacket(m, f, name, ramp([(-3, 15), (16, 14.6), (30, 15)]), lift=2.4, collar=False, folds=creases(.9, .5))


def ladycoat(m, f, name):
    f.lay(m, weave('black', .05), even(-20), even(20), ramp([(-20, 25), (-11, 22), (0, 15), (11, 22), (20, 25)]), lift=.8)
    jacket(m, f, name, ramp([(-3, 1.6), (12, 5.6), (25, 11), (32, 12)]), lift=2.2, folds=creases(.8, .5))


# -------- hats. Worn heights: a man's brows end at 54.6, a woman's near 58.

def brimmed(m, ink, edge, crown, brim, roll=0, at=(0, 0, 0), band=None, ribbon=None, dent=0, upright=0):
    """`crown`: rings (z, half-width, depth). `brim`: height at the head, half-width, depth, front drop, back rise, side droop.

    A negative rise turns the back of the brim down, so that its dark lining shows behind the temples."""
    first, sewn = len(m.vertices), len(m.faces)
    z0, w1, d1, front, back, droop = brim
    lining = shade(edge, 1.3) if back < 0 else edge
    w0, d0 = crown[0][1]-.4, crown[0][2]-.4

    def lean(y):  # the hat sits forward: the front of the crown is lower than the back
        return -front*.42*max(0, -y)/d0 + max(0, back)*.5*max(0, y)/d0
    rows = []
    for k in range(9):
        q = k/8
        row = []
        for j in range(120):
            s, c = sin(tau*j/120), cos(tau*j/120)
            fall_ = front*c if c > 0 else back*c if back > 0 else -back*abs(c)**.8
            z = z0 - fall_*(.42+.58*q) - droop*q*q*abs(s)**2.6 + .25*sin(5*tau*j/120)*q
            row.append(((w0+(w1-w0)*q)*s, -(d0+(d1-d0)*q)*c, z))
        rows.append(row)
    quilt(m, rows, ink, True)
    m.cord(edge, rows[-1]+rows[-1][:1], .52)
    quilt(m, [[(x, y+.1, z-.9) for x, y, z in r] for r in rows], lambda x, y, z: lining, True)
    if back < 0:
        # The hat is drawn over the head, so leave out the part of the brim the skull would hide.
        behind = [i for i in range(sewn, len(m.faces)) if all(m.vertices[v][1] > 0 and abs(m.vertices[v][0]) < w0-1 for v in m.faces[i])]
        for i in reversed(behind):
            del m.faces[i], m.inks[i]
    rings, shell = list(smooth(crown, 5)), []
    for z, w, d in rings:
        row = []
        for j in range(120):
            s, c = sin(tau*j/120), cos(tau*j/120)
            x, y = w*abs(s)**.92*(1 if s > 0 else -1), -d*abs(c)**.92*(1 if c > 0 else -1)
            pinch = dent*exp(-((abs(x)-6.4)/3.4)**2-((z-crown[0][0]-13)/5.4)**2)*max(0, c)
            crease = .32*dent*exp(-(x/2.8)**2)*max(0, (z-crown[0][0]-14)/6)
            row.append((x+upright*(z-crown[0][0]), y+pinch, z+lean(y)-crease))
        shell.append(row)
    quilt(m, shell, ink, True)
    if band:
        rows = [[(w*sin(tau*j/120)*1.03+upright*(z-crown[0][0]), -d*cos(tau*j/120)*1.03, z+lean(-d*cos(tau*j/120))) for j in range(120)]
                for z, w, d in rings if crown[0][0]+.2 <= z <= crown[0][0]+band]
        low, high = crown[0][0]+.2, crown[0][0]+band
        quilt(m, rows, lambda x, y, z: ribbon((z-lean(y)-low)/(high-low)), True)
    turn(m, first, roll, at)


def turn(m, first, roll, at=(0, 0, 0), about=60):
    c, s = cos(roll), sin(roll)
    m.vertices[first:] = [(x*c-(z-about)*s+at[0], y+at[1], x*s+(z-about)*c+about+at[2]) for x, y, z in m.vertices[first:]]


FELT = {'black': ('19191b', '86857f'), 'brown': ('6f5a49', '3d3029'), 'tan': ('8a6330', '4a3018'), 'cream': ('ddd5bd', 'b9ae92')}


def felted(colour):
    tones = [shade(colour, t) for t in (.9, .97, 1.03, 1.12)]
    return lambda x, y, z: tones[int(3.99*grain(1.4*x+300, 1.4*z+y+100))]


def fedora(m, words):
    colour, band = FELT[words[0]]
    # The camera crops the tall crown, as it does in the game.
    crown = [(61.4, 15.8, 18.4), (66, 15.3, 18), (72, 14.6, 17.2), (78, 13.8, 16), (82, 12, 14), (83, .1, .1)]
    brimmed(m, felted(colour), shade(colour, .74), crown, (66.2, 27.4, 25, 11, -17, 3), -.02, band=4.6, ribbon=lambda t: band, dent=4.4)
    if 'press' in words:
        # The card in the band. Blocks of ink: at this size no letter could be read.
        for colour, x0, x1, z0, z1, y in (('f3efe4', 4.4, 13.4, 64, 71.6, -20.6), ('b8362c', 5.4, 12.4, 68, 70, -20.9), ('77716a', 5.4, 11.4, 65.4, 66.4, -20.9)):
            m.patch([[(x+.06*(z-64), y, z-.1*(x-9)) for x in (x0, x1)] for z in (z0, z1)], colour)


def boater(m):
    straw = [shade('c2b48f', t) for t in (.84, .96, 1.04, 1.12)]

    def ink(x, y, z):
        return straw[int(3.99*grain(.5*x+99, 2.6*z))]
    crown = [(60.6, 17, 19), (61, 17.1, 19), (72.6, 16.6, 18.6), (73.6, 16, 18), (73.9, .1, .1)]
    stripes = ('35202e', '7a2230', '35202e')
    brimmed(m, ink, '7a6d50', crown, (60.4, 27.6, 25.4, 3.6, 2.2, .3), .045, band=5, ribbon=lambda t: stripes[min(2, int(3*t))])


def cap(m, name):
    colour = {'rust': '5d3420', 'grey': '5c5b57', 'olive': '5b4b2b', 'moss': '403d2e'}[name]
    tones = [shade(colour, t) for t in ((.8, .95, 1.05, 1.25) if name != 'olive' else (.7, .92, 1.12, 1.5))]

    def ink(x, y, z):
        return tones[int(3.99*grain(1.5*x+300, 1.5*z+100))]
    rows = []
    for z, w, d, y0 in smooth([(56.6, 17, 19, -1), (57.6, 20.8, 22.4, -2), (60.4, 23.2, 25, -3), (65, 23.4, 25, -2), (70, 20.8, 21.6, 0), (74, 15, 15.6, 1),
                               (76.4, 8, 8, 1), (76.9, .1, .1, 1)], 6):
        rows.append([(w*sin(tau*j/96), y0-d*cos(tau*j/96), z-2.2*abs(sin(tau*j/96))**3*max(0, (66-z)/9)
                      + .35*sin(8*tau*j/96)*max(0, (72-z)/12)) for j in range(96)])
    quilt(m, rows, ink, True)
    # A short peak under the cloth, and the seams that meet at the button.
    m.patch([[(x, -26.5-r*(1-(x/16)**2), 58.6-1.5*r/3-.011*x*x) for x in range(-16, 17, 2)] for r in (-2, 1, 3)], shade(colour, .62))
    m.cord(shade(colour, .5), [(x, -29.6+.0106*x*x, 57-.011*x*x) for x in range(-16, 17, 2)], .5)
    for x in (-9, 0, 9):
        m.cord(shade(colour, .62), [(x*q, -25.5+d, z) for q, d, z in ((1.25, -1.6, 62), (1.15, 1.6, 68), (.8, 7.6, 73), (.1, 22, 77))], .26)
    m.bead(shade(colour, .9), 0, 0, 77, 2, 1.6, .9)


def police(m):
    """Eight points held out above a dark band, with the shield in front."""
    first, navy, dark = len(m.vertices), weave('navy', .12), '14131a'
    rows = []
    for z, w, d in smooth([(58.6, 18.4, 21), (62, 18.8, 21.4), (66, 24, 25), (69.6, 27, 27), (72, 26, 26), (75.4, 18, 19), (77.4, 8, 9), (77.8, .1, .1)], 5):
        row = []
        for j in range(128):
            t = tau*j/128
            rib = 1 + .045*cos(8*t)*min(1, max(0, z-62)/5)
            row.append((w*rib*sin(t), -d*rib*cos(t), z - .8*cos(8*t)*max(0, (z-66)/8)))
        rows.append(row)
    quilt(m, rows, navy, True)
    m.loft(dark, [(57.4, 18.2, 21, 0), (58, 19, 21.8, 0), (62, 19.2, 22, 0), (62.6, 18.6, 21.4, 0)], None, 64)
    m.patch([[(x, -21.6-5*r*(1-(x/18.6)**2), 58.8-3.4*r*(1-.5*(x/18.6)**2)-.0095*x*x) for x in range(-18, 19, 2)] for r in (0, .35, .7, 1)], '26242b')
    m.cord('6b6972', [(x, -26.8+.0145*x*x, 55.3-.0047*x*x) for x in range(-17, 18, 2)], .4)
    m.bead('c79a48', 0, -26, 68, 4.4, 1.8, 5)
    m.bead('ead59a', .9, -27.7, 69.4, 1.8, .6, 2.2)
    m.bead('8d6a2c', -1, -27.6, 66, 1.6, .5, 1.6)
    turn(m, first, 0, (0, 0, -2.2))


def biretta(m, name):
    ink = weave(name, .08)
    rows = []
    for z, w in smooth([(57, 15.6), (59, 16.4), (66, 17.2), (71, 18), (73, 17), (75.4, 11), (77.6, 4.6), (79.2, 2), (79.6, .1)], 5):
        rows.append([(w*abs(sin(t))**.7*(1 if sin(t) > 0 else -1), -1.1*w*abs(cos(t))**.7*(1 if cos(t) > 0 else -1), z)
                     for t in (tau*j/96 for j in range(96))])
    quilt(m, rows, ink, True)
    for x in (-8, 8):
        m.cord(shade(CLOTH[name], .5), [(x, -19.2, 58), (x*1.05, -20, 70), (x*.4, -9, 76)], .34)
    m.cord(shade(CLOTH[name], .5), [(16.4*sin(t), -18.6*cos(t), 58.4) for t in (pi*(k/20-.5) for k in range(21))], .5)


def tallhat(m):
    quilt(m, [[(w*sin(tau*j/72), -w*1.05*cos(tau*j/72), z) for j in range(72)] for z, w in ((56.6, .1), (56.8, 17), (62, 17.6), (70, 19), (79.4, 20.8), (79.5, .1))],
          felted('242327'), True)


def kippa(m):
    def ink(x, y, z):
        return CLOTH['royal'] if 68.4 < z < 69.8 else 'e8e5dc'
    quilt(m, [[(w*sin(tau*j/72), 2-w*cos(tau*j/72), z) for j in range(72)] for z, w in smooth([(66.8, 13.6), (69, 12.8), (72, 10.4), (74.4, 6), (75.2, .1)], 5)], ink, True)


def picture(m, name):
    """The long tilted brims: straw, navy and white."""
    colour = {'straw': 'b09850', 'navy': '11133c', 'white': 'e6e3da', 'bottle': '1b1e10', 'copper': 'b56c22'}[name]
    level = name in ('white', 'copper')  # the shallower brim, tilted the other way
    # The brim tilts but the crown stays nearly upright, so it keeps covering the hair.
    dome = [(61, 14.6, 15.4), (65, 15.2, 16), (70, 13.8, 14.6), (74, 9.8, 10.6), (76.4, 3.8, 4.4), (76.8, .1, .1)]
    roll = -.25 if level else .32
    tones = [shade(colour, t) for t in ((.8, .95, 1.05, 1.2) if name in ('straw', 'copper') else (.9, .97, 1.03, 1.1))]

    def ink(x, y, z):
        return tones[int(3.99*grain(1.2*x+300, 2*z+100))]
    at = (1.5, 0, 2.4) if level else (-.5, 0, -1.4)
    brimmed(m, ink, shade(colour, .55), dome, (61.6, 29.4 if level else 33, 24, 5, -5, .6), roll, at, 3 if level else 2.4,
            lambda t: shade(colour, .8 if name == 'white' else .62), upright=.7*roll)


def cloche(m, name):
    crown, brim = {'rust': ('7a3a20', '2b2627'), 'cream': ('c9a955', 'e6dfc9'), 'green': ('23432f', 'b98427')}[name]
    top, low = felted(crown), felted(brim)
    rows = []
    for z, w, d in smooth([(57.6, 15.9, 17), (58.4, 16.4, 18), (63, 16.2, 17.6), (68, 15.4, 16.6), (73, 12, 13), (76, 7, 8), (77, .1, .1)], 6):
        rows.append([(w*sin(tau*j/96), -d*cos(tau*j/96), z-1.4*abs(sin(tau*j/96))**2*max(0, (62-z)/5)) for j in range(96)])
    quilt(m, rows, lambda x, y, z: (low if z < 64.2 else top)(x, y, z), True)
    m.cord(shade(brim, .55), [(16.5*sin(t), -18*cos(t), 64.3) for t in (pi*(k/24-.5) for k in range(25))], .42)
    if name == 'green':
        m.bead('ece5d0', 0, -18.6, 66, 3, 1.4, 3)
        m.bead(INK, 0, -20, 66, 1.1, .5, 1.1)
        m.cord('221f22', [(0, -18, 68), (.4, -16, 74), (.2, -14, 79.2)], [1.2, 1.5, .5])


def beret(m, name):
    first = len(m.vertices)
    white = name == 'white'
    colour = 'e8e5de' if white else '262529'
    ink = felted(colour)
    rows = []
    for z, w, d in smooth([(57.6, 13.8, 15.6), (58.6, 15.8, 17.6), (62, 17.8, 19.4), (66.6, 17, 18), (70.6, 12.6, 13), (72.8, 6, 6), (73.2, .1, .1)], 6):
        rows.append([(w*sin(tau*j/96), -d*cos(tau*j/96), z) for j in range(96)])
    quilt(m, rows, ink, True)
    if white:
        # A turned-up brim, rolled thick on the low side.
        path = [(17.4*sin(t), -19*cos(t), 60) for t in (pi*(k/20-.5) for k in range(21))]
        m.cord(shade(colour, .97), path, [2.6+1.8*k/20 for k in range(21)])
    else:
        m.cord(shade(colour, .55), [(14*sin(t), -16*cos(t), 57.6) for t in (pi*(k/20-.5) for k in range(21))], .7)
    turn(m, first, -.3 if white else .33, (2, 0, 1.4) if white else (-1, 0, 1))


HATS = {'fedora': fedora, 'boater': lambda m, w: boater(m), 'cap': lambda m, w: cap(m, w[0]), 'biretta': lambda m, w: biretta(m, w[0]),
        'tallhat': lambda m, w: tallhat(m), 'kippa': lambda m, w: kippa(m), 'picture': lambda m, w: picture(m, w[0]),
        'cloche': lambda m, w: cloche(m, w[0]), 'beret': lambda m, w: beret(m, w[0])}
MEN = {
    'tie': lambda m, f, w: (shirt(m, f, 'white'), tie(m, f, w[0])), 'bow': lambda m, f, w: (shirt(m, f, 'white'), bow(m, f, w[0])),
    'shirt': lambda m, f, w: shirt(m, f, w[0]), 'jacket': lambda m, f, w: jacket(m, f, w[0]), 'coat': lambda m, f, w: coat(m, f, w[0]),
    'camera': lambda m, f, w: (coat(m, f, w[0]), camera(m, f, w[0], 'brass' in w)), 'open': lambda m, f, w: opened(m, f, w[0], 'loose' in w),
    'crew': lambda m, f, w: crew(m, f, w[0]), 'polo': lambda m, f, w: crew(m, f, w[0], True), 'vest': lambda m, f, w: vest(m, f),
    'dungarees': lambda m, f, w: dungarees(m, f), 'sheepskin': lambda m, f, w: sheepskin(m, f), 'sweater': lambda m, f, w: sweater(m, f),
    'crewcoat': lambda m, f, w: crewcoat(m, f, *w), 'over': lambda m, f, w: jacket(m, f, w[0], SIDE, lift=2.8),
    'cleric': lambda m, f, w: cleric(m, f), 'apron': apron, 'dinner': dinner, 'shawl': lambda m, f, w: shawl(m, f),
    'cassock': lambda m, f, w: cassock(m, f, w[0], 'open' not in w, next((x for x in w[1:] if x in CLOTH), None)),
    'robe': lambda m, f, w: robe(m, f), 'elder': lambda m, f, w: (cassock(m, f, 'black', False), beard(m, f, w[0])),
    'patrol': lambda m, f, w: (tunic(m, f), police(m)),
}
WOMEN = {
    'scoop': lambda m, f, w: scoop(m, f, w[0]), 'camisole': lambda m, f, w: camisole(m, f), 'vee': vee, 'blouse': blouse,
    'shell': lambda m, f, w: shell(m, f, w[0]), 'bolero': lambda m, f, w: bolero(m, f, w[0]), 'standcoat': standcoat, 'furcoat': furcoat, 'cape': lambda m, f, w: cape(m, f, w[0]),
    'coat': lambda m, f, w: ladycoat(m, f, w[0]),
}


def make(m, name):
    """Sew one garment from its name. '+' joins a hat to the coat it always comes with."""
    for part in name.split(' + '):
        kind, *words = part.split()
        if kind in HATS:
            HATS[kind](m, words)
        elif kind == 'lady':
            WOMEN[words[0]](m, Fit(True), words[1:])
        else:
            MEN[kind](m, Fit(False), words)


def dress(m, names):
    for name in names:
        make(m, name)
