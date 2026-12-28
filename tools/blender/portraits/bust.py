# SPDX-License-Identifier: GPL-3.0-or-later
"""The card portraits' own heads: one build of skull per sitter, six expressions, four haircuts.

Coordinates are the men's (z up from the bottom of an 80-unit frame, +y away from the lens);
layout.fit brings the finished head of a woman to her smaller sitting. `classic.py` remains the
head of the book's small scenes. Who has which build, hair, brows and mouth is in cast.py.
"""
from math import cos, exp, floor, pi, sin, sqrt, tau

if __package__:
    from . import layout
    from .classic import GOLD, INK, shade, smooth
else:
    import layout
    from classic import GOLD, INK, shade, smooth

# Rounder than a box, squarer than an ellipse: a front plane, then a turn into the side of the face.
CORNER = .84


def blend(a, b, t):
    p, q = bytes.fromhex(a), bytes.fromhex(b)
    return bytes(min(255, max(0, round(u + (v-u)*t))) for u, v in zip(p, q)).hex()


def grain(*at):
    """A repeatable value from 0 to 1 for a spot. Python's own hash changes between builds."""
    n = 2166136261
    for v in at:
        n = ((n ^ (int(floor(v)) & 0xffff)) * 16777619) & 0xffffffff
    n ^= n >> 15
    n = (n * 2246822519) & 0xffffffff
    return ((n ^ (n >> 13)) & 0xffff) / 65535


def ramp(points):
    """A height for every x, straight between the given (x, height) corners."""
    def at(x):
        for (a, p), (b, q) in zip(points, points[1:]):
            if x <= b:
                return p + (q-p)*max(0, x-a)/(b-a)
        return points[-1][1]
    return at


def quilt(m, rows, ink, closed=False, front=False):
    """A patch whose colour is asked for spot by spot: complexion, combed hair, woven cloth.
    A striped weave is asked by column, so that its lines run with the cut. `front` leaves out
    the far side, where it would show through the opening for a face."""
    column = getattr(ink, 'column', None)
    start, width = len(m.vertices), len(rows[0])
    for row in rows:
        m.vertices.extend(row)
    for j in range(len(rows)-1):
        for i in range(width if closed else width-1):
            a, k = start + width*j, (i+1) % width
            p, q = rows[j][i], rows[j+1][k]
            if front and (p[1]+q[1])/2 > 2.4:
                continue
            colour = column(i) if column else ink(*((u+v)/2 for u, v in zip(p, q)))
            m.faces.append((a+k, a+i, a+width+i, a+width+k))
            m.inks.append(m.materials.setdefault(colour, len(m.materials)))


def head(m, f, woman):
    """The skull, nose, muzzle and ears. Returns a point on the face for any (x, z)."""
    rings = list(smooth([
        (f.chin, .1, .1, -9.4), (f.chin+.45, .62*f.point, 4, -9.2), (f.chin+2, 1.22*f.point+.6, 8, -6.8),
        (f.chin+5.4, f.jaw*f.corner, 11.6, -3), (34.5, f.jaw, 14, -.4),
        (39.5, .4*f.jaw+.6*f.cheek, 15.7, .8), (45, f.cheek, 17, 1.9), (50, f.temple, 17.5, 2.3),
        (56, f.temple+.35, 17.7, 2.1), (61.5, .93*f.temple, 16.2, 2), (66.3, .74*f.temple, 12.6, 2),
        (69.4, .46*f.temple, 8, 2), (71, .2*f.temple, 3.6, 2), (71.5, .1, .1, 2)], 9))
    wing, tip = 2.5*f.nose, 39.6 - f.drop

    def relief(x, z):
        u = abs(x)

        def pad(cx, cz, w, h):
            return exp(-((u-cx)/w)**2 - ((z-cz)/h)**2)

        # The orbit sits back under the brow; the cheekbone turns outside the pupil.
        y = 2.1*pad(6.9, 47.6, 4.4, 3.1) - f.ridge*pad(6.6, 52.2, 6.2, 2.1)
        y -= f.bone*pad(10.6, 42.4, 4.6, 3.6) + .5*pad(6.9, 44.6, 3.6, 1.2)
        y += f.hollow*pad(11.4, 36, 3.8, 4.8) + .7*f.age*pad(7, 43.8, 3.6, .8)
        # Radix, bridge, tip and wings, and the turn under them.
        y -= (4.6-.8*woman)*pad(0, 44.6, 2.1*f.nose, 6.6)
        y -= (4.2+.3*f.age-.5*woman)*pad(0, tip, wing, 2.1) + 2.7*pad(wing+.2, tip-.5, 1.4, 1.4)
        y += .8*pad(0, tip-2.5, 2.8, .9) + .4*pad(0, 36, .7, 1.2)
        # Muzzle, lip furrow and chin.
        y -= 1.7*pad(0, 33.8, 6.8, 3.3) + (1.3+.12*f.point)*pad(0, f.chin+3.4, 1.2*f.point, 2.7)
        y += .9*pad(0, 29.6, 4.2, 1.2) + .6*pad(5.9, 33.4, .9, 1.4)
        y += (.4+.8*f.age+.35*f.hollow)*pad(5.4+.42*(36.5-z), 35.4, 1, 4.6)
        # Two muscles knit above the nose.
        return y - .55*f.ridge*pad(2.5, 51, 1.4, 2)

    def round_(t):
        s, c = sin(t), cos(t)
        return (abs(s)**CORNER*(1 if s > 0 else -1), abs(c)**CORNER*(1 if c > 0 else -1))

    def front(x, z, lift=0):
        for a, b in zip(rings, rings[1:]):
            if z <= b[0]:
                t = (z-a[0]) / (b[0]-a[0])
                w, d, y = (u+t*(v-u) for u, v in zip(a[1:], b[1:]))
                bow = max(0, 1-(abs(x)/w)**(2/CORNER))**(CORNER/2)
                return x, y - d*bow + relief(x, z)*min(1, 2*bow) - lift, z
        raise ValueError(z)

    rows = []
    for z, w, d, y in rings:
        row = []
        for i in range(144):
            s, c = round_(tau*i/144)
            row.append((w*s, y - d*c + relief(w*s, z)*min(1, max(0, 2*c)), z))
        rows.append(row)
    rose, stubble = blend(f.skin, 'b4442f', .13 if woman else .1), blend(f.skin, '4d4138', 0 if woman else .8*f.shadow)

    def flesh(x, y, z):
        u = abs(x)
        warm = exp(-((u-8.5)/4)**2-((z-41)/3.4)**2) + .9*exp(-(x/2.6)**2-((z-tip)/2.4)**2)
        beard = min(1, max(0, (39-z-.25*max(0, 9-u))/6)) * min(1, max(.3, (u-1)/5))
        # Break the steps between the tones with a stipple.
        d = grain(9*x+300, 9*z) - .5
        tone = blend(f.skin, rose, min(6, max(0, round(6*min(1, warm)+d)))/6)
        return blend(tone, stubble, min(6, max(0, round(6*beard+d)))/6)

    quilt(m, rows, flesh, True)
    for s in (-1, 1):
        m.cord(shade(f.skin, .36), [front(s*(wing+.8*t), tip-1.35+.4*t, .14) for t in (-1, 0, 1)], [.1, .5, .08])
        edge = f.cheek + .1

        def rim(x, y, z, t):
            return x + s*(edge + .16*(z-45)), y - 1, z
        lobe = 39.4 - .9*(f.ear-1)
        m.loft(blend(shade(f.skin, .93), 'b4442f', .07), smooth([
            (lobe, .2, .2, 0), (lobe+1.5, 1.6*f.ear, 1.4, 0), (46, 2.5*f.ear, 1.9, 0), (50, 2.3*f.ear, 1.6, 0),
            (51.8, .2, .1, 0)]), rim)
        m.cord(shade(f.skin, .55), [(s*(edge+x), -2.8, z) for x, z in
               [(.1, 42), (.5, 45), (1.5*f.ear, 49), (.3, 49.6)]], [.05, .58, .42, .16])
        if woman:
            m.bead(GOLD, s*(edge-.4), -3, 39.6, .95, .8, 1.2)
    for i in range(round(3*f.age)):
        z = 55.4 + 2.5*i
        m.cord(shade(f.skin, .76), [front(x, z+.014*x*x, .04) for x in range(-8, 9)], .17)
    if f.age > .5:
        for s in (-1, 1):
            m.cord(shade(f.skin, .7), [front(s*x, z, .05) for x, z in ((3.4, 38.6), (5.4, 36.4), (6.9, 33.4), (7.2, 31))],
                   [.05, .24, .24, .05])
    return front


# Height of each brow at its inner end, its high point and its outer end, and how heavy it is.
BROWS = {
    'calm': (51.5, 53.1, 51.5, .84), 'low': (50.4, 51.7, 51.5, .98), 'flat': (51.1, 51.9, 51, .72),
    'raised': (52.5, 54.6, 52.4, .84), 'fierce': (49.9, 52.4, 54.3, 1), 'bold': (51.2, 53, 51.9, 1.24),
}
IRIS = {'brown': '3a2318', 'blue': '3c5c70', 'grey': '4b5a5c', 'green': '4b5a37', 'black': '1d1512'}


def eyes(m, f, look, woman, front):
    """`look`: a brow from BROWS, then any of narrow, tired, tint, wire, thin, round, monocle, shades."""
    brow, *more = look.split()
    inner, high, outer, weight = BROWS[brow]
    opening = f.lid * (.56 if 'narrow' in more else .8 if 'tired' in more or brow == 'low' else 1)
    dark = f.brow
    for s in (-1, 1):
        # The lids are drawn a little wide of life and the eyeball is not: what is
        # left over is the white on each side of the iris, the last thing to go at 64.
        upper, lower, fold, ridge, middle = [], [], [], [], []
        for j in range(25):
            t = j/24
            u = 2*t - 1
            x = s*(6.95 + 3.75*u)
            z = 47.7 + (.25+.25*woman)*u
            arch = (1-u*u)*(1-.16*u)
            upper.append(front(x, z+1.62*opening*arch, .26))
            lower.append(front(x, z-1.02*opening*arch, .24))
            middle.append(front(x, z+.2, .2+.55*arch))
            fold.append(front(x, z+1.62*opening*arch+.95, .1))
            q = 1-t
            h = q*q*inner + 2*q*t*(2*high-(inner+outer)/2) + t*t*outer
            ridge.append(front(s*(2.7+(9.2+.3*weight)*t), h, .34))
        m.patch([lower, middle, upper], 'eye:efe7dc')
        x, y, z = front(s*6.95, 47.85, .84)
        tall = min(1.42, 1.3*opening)
        m.bead(IRIS[f.iris], x, y, z, 1.45, .44, tall)
        m.bead(INK, x, y-.4, z, .8, .16, min(.86, tall*.8))
        m.bead('eye:fff6e4', x+.5, y-.56, z+.42*tall, .36, .16, .32)
        taper = [max(.05, sin(pi*j/24)**.55) for j in range(25)]
        if 'tint' in more:
            m.patch([upper, fold], '5b8496')
        m.cord(shade(f.skin, .62), fold, [.2*r for r in taper])
        m.cord(shade(f.skin, .74), lower, [.24*r for r in taper])
        m.cord(INK if woman else blend(shade(f.skin, .3), '20120e', .5), upper, [(.62 if woman else .47)*r for r in taper])
        if woman:
            m.cord(INK, [front(s*(10.3+t), 47.95+.75*t, .3) for t in (0, .5, 1)], [.42, .3, .08])
        body = [weight*(.62 if woman else 1)*r**.35*(1-.5*j/24) for j, r in enumerate(taper)]
        m.cord(dark, ridge, body)
        m.cord(dark, [(x, y, z+.5*body[j]) for j, (x, y, z) in enumerate(ridge)], [.8*r for r in body])
        if brow == 'fierce':
            m.cord(shade(f.skin, .56), [front(s*(1.7+.15*k), 49.4+k, .08) for k in range(4)], [.05, .3, .26, .05])
        if 'tired' in more or f.age > .5:
            m.cord(shade(f.skin, .7), [front(s*(4+t), 44.9-.35*sin(t), .06) for t in range(7)], [.05, .18, .22, .24, .2, .14, .05])
        spectacles(m, s, more)
    if {'wire', 'thin', 'round', 'shades'} & set(more):
        metal, r = RIMS[next(k for k in more if k in RIMS)][:2]
        m.cord(metal, [(-2.2, -19.7, 48.2), (0, -20.9, 48.9), (2.2, -19.7, 48.2)], r)


# Rim colour, its thickness, half-width and half-height of the lens.
RIMS = {'wire': ('98a5a6', .33, 4.9, 4.3), 'thin': ('6b5442', .27, 4.7, 4), 'round': ('17110f', .5, 5, 4.6),
        'shades': ('17110f', .5, 5, 3.3)}


def spectacles(m, s, more):
    kind = next((k for k in more if k in RIMS), None)
    if 'monocle' in more and s > 0:
        kind = 'thin'
    if kind is None:
        return
    metal, r, w, h = RIMS[kind]
    rim = [(s*7.05 + w*cos(t), -19.6, 47.7 + h*sin(t)) for t in (j*tau/44 for j in range(45))]
    m.cord(metal, rim, r)
    if kind == 'shades':
        m.patch([[(s*7.05 + w*cos(t)*q, -19.4, 47.7 + h*sin(t)*q) for t in (j*tau/44 for j in range(45))]
                 for q in (.02, .5, 1)], '1a1413')
        m.cord('75655a', [(s*7.05+u, -19.9, 48.9+.4*u) for u in (-1.8, -.6, .6)], [.05, .34, .05])
    if 'monocle' in more:
        m.cord(metal, [(s*11.7, -19, 46), (s*13, -16, 42), (s*13.4, -14, 36)], .2)
    else:
        m.cord(metal, [(s*(7.05+w), -19, 48.2), (s*16.4, -4, 48.8)], .8*r)


# Points of the right half of each moustache, from the groove under the nose, and the
# thickness at each. The gap, the slope and the taper are what tells one man's from another's.
MOUSTACHES = {
    'pencil': (((.5, 36.3), (2.6, 36.6), (5.2, 35.4), (7.6, 33.4)), (.3, .62, .5, .1)),
    'chevron': (((.2, 36.7), (2, 36.5), (4.6, 35.5), (6.9, 34.1)), (.75, 1.12, .92, .14)),
    'droop': (((.1, 37), (2.6, 36.9), (5.6, 35.2), (8.4, 32.2)), (.6, .95, .78, .12)),
    'tent': (((.2, 37), (1.3, 36.3), (2.6, 35.2), (3.7, 33.9)), (.62, .6, .46, .1)),
    'brush': (((.3, 36.6), (2.2, 36.3), (4, 35.5), (6.6, 34.7)), (.95, 1.15, .62, .12)),
    'curl': (((.4, 36.4), (3, 36.2), (5.8, 34.9), (8.1, 35.4)), (.62, 1, .6, .12)),
}
LIPS = {'': (0, 1), 'smile': (1, 1), 'frown': (-.9, .9), 'full': (.15, 1.35), 'tight': (-.1, .6), 'wry': (.45, .9)}


def mouth(m, f, look, woman, front):
    """`look`: a shape from LIPS, and for the few men who have it a moustache, chin beard or both.
    A woman's look ends with the colour of her lipstick."""
    words = look.split()
    shape = next((w for w in words if w in LIPS), '')
    bend, plump = LIPS[shape]
    plump *= f.lips * (1.3 if woman else 1)
    red = words[-1] if woman else blend(shade(f.skin, .82), '9c4034', .32)
    width = 5.7 + .3*(shape == 'smile') - .2*woman
    for s in (-1, 1):
        top, seam, bottom = [], [], []
        for i in range(17):
            t = i/16
            x = s*width*t
            z = 33.7 + 1.05*bend*t*t - .16*sin(t*pi) + (.4*s*t if shape == 'wry' else 0)
            swell = (1-t*t)*plump
            top.append(front(x, z + (1+.42*sin(t*tau))*swell, .14))
            seam.append(front(x, z, .24+.6*swell))
            bottom.append(front(x, z-1.3*swell, .2))
        m.patch([bottom, seam], shade(red, 1.16))
        m.patch([seam, top], shade(red, .92))
        m.cord(blend(shade(red, .4), INK, .3), seam, .25)
        m.bead(shade(f.skin, .55), *seam[-1], .4, .28, .5)
    m.cord(shade(f.skin, .72), [front(x, 30.6-.012*x*x, .05) for x in range(-4, 5)], [.04]+[.24]*7+[.04])
    hair = f.whisker  # no satin: a bright glint here would print as a grey mouth
    style = next((w for w in words if w in MOUSTACHES), None)
    for s in (-1, 1):
        if style:
            path, girth = MOUSTACHES[style]
            m.cord(hair, list(smooth([front(s*x, z, .62) for x, z in path], 5)),
                   [g for a, b in zip(girth, girth[1:]) for g in (a+(b-a)*k/5 for k in range(5))] + [girth[-1]])
        if 'goatee' in words or 'beard' in words:
            # Round the corners of the mouth and under the chin.
            ring = [(7.3, 33.4), (7.4, 31), (6.9, 28.4), (5.2, f.chin+2.6)]
            m.cord(hair, [front(s*x, z, .4) for x, z in ring], [.3, .78, .92, .7])
    if 'goatee' in words:
        m.cord(hair, [front(0, z, .5) for z in (31, 30, 29, 28.2)], [.5, 1.05, .8, .12])
    if 'beard' in words:
        rows = [[front(x*(6.4-.11*(z-f.chin-2)**2/4), z, .5+.35*(1-x*x)) for x in (k/8-1 for k in range(17))]
                for z in (f.chin+1.4+.8*k for k in range(9)) if z < 31.2]
        quilt(m, rows, combed(f.whisker, 1.1))


def combed(colour, scale=1, lean=0):
    """Locks: three tones of one dye, running down the head or across it."""
    tones = [('hair:'+shade(colour, t)) for t in (.84, .94, 1, 1.1)]

    def ink(x, y, z):
        lock = scale*(1.25*x + lean*z)
        return tones[min(3, int(4*(.65*grain(lock+400) + .35*grain(2*lock+90, z/5))))]
    return ink


def scalp(m, f, colour, edge, bulk=1.1, tall=0, square=.92, lean=0, ruffle=.3, split=None, tone=None, front=False):
    """Hair from `edge(x)` to the crown. Everything round the back reaches the nape."""
    side, top = f.temple + bulk, 71.5 + .9*min(bulk, 2.4) + tall
    rows, n = [], 34
    for i in range(n+1):
        t = i/n
        row = []
        for j in range(160):
            a, b = sin(tau*j/160), cos(tau*j/160)
            sa, sb = (abs(v)**CORNER*(1 if v > 0 else -1) for v in (a, b))
            low = edge(side*sa) if b > 0 else edge(side*(1 if a > 0 else -1)) - 12*min(1, -2*b)
            low = min(low, top-1.6)
            base = 52
            lat = (low-base)/(top-base)
            arc = lat + (1-lat)*t
            flare = 1 if arc < 0 else max(0, 1-arc**2.3)**(.5*square+.06)
            wave = ruffle*(sin(17*tau*j/160+lean*9*t) + .5*sin(41*tau*j/160+2*t))*(1-.6*t)
            groove = 0
            if split is not None and b > 0:
                groove = 1.5*exp(-((side*sa*flare-split)/.8)**2)
            lift = -.95 if i == 0 else 0  # turn the hem under, so that it casts its own shadow
            row.append(((side+wave+lift)*sa*flare, 2-(18.1+bulk+wave+lift-groove)*sb*flare,
                        base+(top-base)*arc - groove*.9))
        rows.append(row)
    ink = combed(colour, 1, lean)
    if tone:
        plain, dyed = ink, combed(tone[0], 1, lean)
        ink = lambda x, y, z: dyed(x, y, z) if tone[1](x, z) else plain(x, y, z)  # noqa: E731
    quilt(m, rows, ink, True, front)


# Hairlines, left to right as the lens sees them. The sides drop to the ear.
def crop(brow=62.4, burn=48.5, corner=12.4):
    return ramp([(-15.6, burn), (-14.6, 53), (-corner, brow-2.2), (-corner+2.4, brow), (corner-2.4, brow),
                 (corner, brow-2.2), (14.6, 53), (15.6, burn)])


def sweep(part, low=57.4, high=63.6, burn=49):
    """Falls away from a side part."""
    line = [(-15.6, burn), (-14.4, 55), (part, high), (part+1.8, high-1), (13.2, 58.6), (14.6, 53), (15.6, burn)]
    if part > 0:
        line = [(-15.6, burn), (-14.6, 53), (-13.4, low), (-7, low+.6), (part-1.2, high-2), (part, high),
                (14, 57), (15.6, burn)]
    else:
        line = [(-15.6, burn), (-14, 57), (part, high), (part+1.2, high-2), (7, low+.6), (13.4, low), (14.6, 53), (15.6, burn)]
    return ramp(line)


def temples(high=65.4, low=57.2, inner=7.6):
    return ramp([(-15.6, 49), (-14.7, 55), (-13.6, low), (-inner, low), (-inner+1.2, high), (inner-1.2, high),
                 (inner, low), (13.6, low), (14.7, 55), (15.6, 49)])


def peak(centre=61, sides=66.4, burn=47):
    return ramp([(-15.6, burn), (-14.6, 56), (-11.6, 61), (-7, sides), (-2.4, 64), (0, centre), (2.4, 64), (7, sides),
                 (11.6, 61), (14.6, 56), (15.6, burn)])


def hairdo(m, f, look, woman, front):
    """`look`: a style, its colour and sometimes a second colour."""
    style, colour, *second = look.split()
    dye = DYES[colour]
    tone = DYES[second[0]] if second else None
    if woman:
        return dressed(m, f, style, dye, tone)
    if style == 'bald':
        return
    if style == 'crop':
        scalp(m, f, dye, crop(), 1)
    elif style == 'buzz':
        scalp(m, f, dye, crop(62, 49), .45, ruffle=.1)
    elif style == 'slick':
        scalp(m, f, dye, crop(63.4, 49, 13), .9, ruffle=.12, lean=.25)
    elif style == 'flat':
        scalp(m, f, dye, crop(63, 48, 13.4), 1.9, 1.2, square=.62)
    elif style == 'flatpart':
        scalp(m, f, dye, crop(63, 48, 13.4), 1.9, 1, square=.62, split=0)
        parting(m, f, 0, 2.6, 1.2)
    elif style == 'middle':
        scalp(m, f, dye, crop(63, 48.5, 13), 1.1, split=0, ruffle=.14)
        parting(m, f, 0, 1)
    elif style == 'left':
        scalp(m, f, dye, sweep(-6.2), 1.5, .8, lean=-.6, tone=tone and (tone, lambda x, z: x < -4))
    elif style == 'right':
        scalp(m, f, dye, sweep(6.2), 1.5, .8, lean=.6)
    elif style == 'tall':
        scalp(m, f, dye, sweep(6.2, 59, 65), 1.7, 2.6, square=.8, lean=.5)
    elif style == 'temples':
        scalp(m, f, dye, temples(), 1.2, split=0 if second else None)
    elif style == 'curly':
        scalp(m, f, dye, temples(65.4, 59.4, 8.6), 1, ruffle=.7)
    elif style == 'peak':
        scalp(m, f, dye, peak(), 1.4, .6, square=.8)
    elif style == 'receding':
        scalp(m, f, dye, peak(63, 68.6, 45), 1.5, .8, square=.8, ruffle=.5)
    elif style == 'high':
        scalp(m, f, dye, ramp([(-15.6, 46), (-14.4, 58), (-12.4, 64.6), (-9, 66.4), (9, 66.4), (12.4, 64.6), (14.4, 58),
                               (15.6, 46)]), 1.3, 1.6, square=1.1)
    elif style in ('pate', 'tuft'):
        # Hair at the sides and over the top edge only.
        line = [(-15.6, 44), (-14.7, 58), (-13, 66), (-10, 69.3), (10, 69.3), (13, 66), (14.7, 58), (15.6, 44)]
        if style == 'tuft':
            line[3:5] = [(-9, 70), (-5, 69), (-3.6, 66), (3.2, 66), (4.8, 69), (9, 70)]
        scalp(m, f, dye, ramp(line), .75, square=1, ruffle=.15)
    elif style == 'fringe':
        # A man bald on top: close hair above the ears and nothing over the brow.
        scalp(m, f, dye, ramp([(-15.8, 44), (-15, 57), (-14.2, 63), (-12.6, 68.6), (-9, 71.6), (9, 71.6), (12.6, 68.6), (14.2, 63),
                               (15, 57), (15.8, 44)]), .55, square=1, ruffle=.25)
    elif style == 'thin':
        # Receding temples, a flat top brushed back and short sides.
        scalp(m, f, dye, ramp([(-15.7, 45), (-14.6, 56), (-13.4, 63), (-11.8, 67), (-8, 68.8), (-3, 67), (3, 67), (8, 68.8), (11.8, 67), (13.4, 63),
                               (14.6, 56), (15.7, 45)]), 1.6, .4, square=.8, ruffle=.3, lean=.2)
    else:
        raise ValueError(style)


def parting(m, f, x, bulk, tall=0):
    """The scalp showing along a parting."""
    top = 71.5 + .9*bulk + tall
    path = []
    for k in range(9):
        t = k/8
        arc = .56 + .43*t
        path.append((x*(1-.3*t), 2-(18.4+bulk)*max(0, 1-arc**2.3)**.5, 52+(top-52)*arc-.3))
    m.cord(shade(f.skin, .84), path, .42)


def fall(m, f, side, ink, top, bottom, inner, outer, wave=0, beat=.5, depth=6, phase=0):
    """A side of long hair, from its inner to its outer edge, hung in front of the shoulder."""
    rows = []
    n = max(8, round((top-bottom)*1.4))
    for i in range(n+1):
        z = bottom + (top-bottom)*i/n
        tail = min(1, (z-bottom+.4)/2.2)**.5
        a, b = inner(z), outer(z) + wave*sin(beat*z+phase)
        a += (1-tail)*(b-a)*.32
        row = []
        for j in range(21):
            t = j/20
            curl = .5*wave*sin(beat*z*1.3+phase+5*t)
            row.append((side*(a+(b-a)*(1-(1-t)*(1-t*(1-tail)*.4))), 1-depth*tail*sin(pi*(.12+.8*t))**.7-curl, z))
        rows.append(row)
    quilt(m, rows if side > 0 else [r[::-1] for r in rows], ink)


def dressed(m, f, style, dye, tone):
    """Women's hair. Nothing may cross the eyes' cut or the neck's: see convert.parts."""
    ink = combed(dye)
    high = ramp([(-15.6, 47), (-14.6, 57), (-11.5, 62.4), (-7.5, 64.8), (0, 63.6), (7.5, 64.8), (11.5, 62.4), (14.6, 57), (15.6, 47)])
    bangs = ramp([(-15.6, 47), (-14.8, 55.4), (-13.6, 55.6), (0, 56.2), (13.6, 55.6), (14.8, 55.4), (15.6, 47)])
    slant = sweep(6.5, 56.6, 63.6, 47)
    band = tone and (tone, lambda x, z: z < 62.5)

    def sides(bottom, inner, outer, **kw):
        for k, s in enumerate((-1, 1)):
            fall(m, f, s, combed(tone, 1) if tone and s < 0 and style in ('layers', 'long') else ink, 62, bottom,
                 ramp(inner), ramp(outer), phase=k*1.3, **kw)

    face = [(20, 10.6), (38, 11.4), (42, 14.3), (54, 14.4), (62, 10)]
    if style in ('short', 'fringed'):
        scalp(m, f, dye, slant if style == 'fringed' else high, 2.4, .3, lean=.3, tone=band)
        sides(43, [(42, 14.4), (60, 12)], [(42, 16.4), (50, 18), (56, 17.4), (62, 13.6)])
    elif style == 'close':
        scalp(m, f, dye, ramp([(-15.6, 48), (-14.4, 58), (-10, 63.5), (10, 63.5), (14.4, 58), (15.6, 48)]), .6, ruffle=.12)
    elif style in ('bob', 'bangs', 'pageboy', 'split'):
        line = {'bob': high, 'bangs': bangs, 'pageboy': slant, 'split': high}[style]
        scalp(m, f, dye, line, 2.9, .6, split=0 if style == 'split' else None, tone=band)
        if style == 'split':
            parting(m, f, 0, 2, .6)
        sides(29.6, face, [(28, 15), (31, 18.6), (36, 20.2), (46, 20), (56, 18.2), (62, 13.8)])
    elif style in ('long', 'curtain', 'fall'):
        line = {'long': high, 'curtain': ramp([(-15.6, 47), (-13.8, 56), (-7, 60), (0, 66), (7, 60), (13.8, 56), (15.6, 47)]),
                'fall': bangs}[style]
        scalp(m, f, dye, line, 2.7, .5, tone=band if style != 'long' else None)
        sides(13, face, [(12, 18), (24, 19.8), (46, 19.8), (56, 18), (62, 13.8)], wave=.25, beat=.3)
    elif style == 'layers':
        scalp(m, f, dye, sweep(2.5, 58, 65, 47), 2.4, 2, ruffle=.6, square=.8, tone=band)
        sides(22, face, [(20, 12), (26, 16.6), (34, 19.6), (44, 20.4), (54, 18.6), (62, 13.4)], wave=.45, beat=.55)
    elif style in ('waves', 'mane'):
        big = 6.5 if style == 'mane' else 2.8
        scalp(m, f, dye, high, 3.4+.3*big, .5*big, ruffle=.7, square=.8)
        sides(17 if style == 'mane' else 25, face, [(14, 15+big), (22, 19.5+big), (34, 20+big), (46, 18.6+.8*big), (55, 17+.6*big), (62, 13.4)],
              wave=.8, beat=.46, depth=8)
    elif style == 'afro':
        scalp(m, f, dye, ramp([(-15.6, 46), (-13.8, 57), (-9, 62.6), (9, 62.6), (13.8, 57), (15.6, 46)]), 7, 4.4, square=.95, ruffle=.5)
        sides(33, face, [(32, 15), (36, 20), (42, 23), (50, 24), (57, 22.4), (62, 17.6)], depth=8)
    elif style in ('buns', 'bun', 'tail'):
        scalp(m, f, dye, high, 2.6, .4, tone=band)
        for s in ((-1, 1) if style != 'bun' else (-1,)):
            low = 9 if style == 'tail' else 0
            m.loft('hair:'+shade(dye, .9), smooth([(20-low, .3, .3, 7), (23-low, 3.6, 4, 7), (29, 5, 5, 7), (35, 4, 4, 7), (38, .3, .3, 7)]),
                   lambda x, y, z, t, s=s: (x+s*(14.4 if low else 15.6), y, z), 28)
        sides(44, [(42, 14.4), (60, 12)], [(42, 16), (50, 17.8), (56, 17.4), (62, 13.6)])
    elif style == 'topknot':
        scalp(m, f, dye, high, 2.6, .4)
        m.loft('hair:'+dye, smooth([(70, 6, 6, 2), (73, 7.6, 7, 2), (76.4, 6.4, 6, 2), (78.6, 3, 3, 2), (79, .2, .2, 2)]), None, 28)
        for s in (-1, 1):
            m.loft('hair:'+shade(dye, .9), smooth([(22, .3, .3, 7), (25, 3, 4, 7), (31, 4, 5, 7), (37, .3, .3, 7)]),
                   lambda x, y, z, t, s=s: (x+s*14.6, y, z), 28)
        sides(44, [(42, 14.4), (60, 12)], [(42, 16), (50, 17.8), (56, 17.4), (62, 13.6)])
    elif style == 'flick':
        scalp(m, f, dye, high, 2.7, .5)
        sides(23, face, [(22, 18), (25, 21.6), (30, 22), (36, 18.6), (48, 17.8), (56, 16.6), (62, 13)], depth=7)
    elif style == 'plaits':
        scalp(m, f, dye, high, 2.8, .5)
        for s in (-1, 1):
            for k in range(5):
                x = 14.6 + 1.35*k
                m.cord('hair:'+shade(dye, (.8, 1.05, .9, 1.15, .85)[k]),
                       [(s*(x+.25*sin(z)+(.09 if s < 0 else .02)*(50-z)*(k > 2)), -3-(k % 2)-.5*sin(2*z), z) for z in
                        (60-1.2*q for q in range(38 if s > 0 or k > 2 else 33))], .95)
    else:
        raise ValueError(style)


DYES = {'black': '1b1717', 'brown': '43281a', 'dark': '2c1a13', 'auburn': '5f2715', 'red': '8f2f18', 'ginger': '93501f',
        'copper': '74401a', 'chestnut': '5a3724', 'sandy': '876a42', 'blond': 'b8985a', 'gold': 'a8824a', 'pale': 'e2cc98', 'olive': '7d6a38',
        'grey': '8b867e', 'silver': 'b4b0a6', 'steel': '565450', 'rusty': '4a2016', 'white': 'd6d2c8', 'umber': '594a3c', 'mahogany': '35170f'}


def torso(woman):
    """Half-width of the bare shoulders at each height, and a point on the chest. Cloth is cut from it too."""
    if woman:
        line = [(-6, 34.4), (6, 35), (13, 35.2), (18, 34), (21.5, 31), (24, 26), (25.8, 19), (27.6, 12.6), (30, 9.4), (34, 8.3), (44, 8.1)]
        deep = [(-6, 22), (10, 20), (20, 15), (26, 11.6), (30, 9), (44, 8.6)]
    else:
        line = [(-6, 42), (10, 42), (14.6, 40.6), (17.6, 37), (19.6, 31), (21.6, 24), (23.4, 18), (25.6, 14.2), (28, 12.4), (40, 12)]
        deep = [(-6, 23), (10, 21), (18, 17), (24, 13), (29, 11), (40, 10.6)]
    wide, thick = ramp(list(smooth(line, 6))), ramp(list(smooth(deep, 6)))
    centre = ramp([(20, 0), (32, 2.4)])

    def chest(x, z, pad=0):
        w, d = wide(z)+pad, thick(z)+pad
        return x, centre(z) - d*max(0, 1-(abs(x)/w)**2.3)**.5, z
    return wide, chest


def shoulders(m, f, woman):
    wide, chest = torso(woman)
    rows = []
    for i in range(70):
        z = -3 + .58*i
        w = wide(z)
        rows.append([chest(w*sin(pi*(j/60-.5)), z) for j in range(61)])
    vest = '1c1a1d'

    def ink(x, y, z):
        u = abs(x)
        if woman:
            # A plain black bodice. Every blouse and dress goes over it.
            if (z < 7.4 + .021*u*u and u < 24.5) or (22.5 < u < 25.2 and z < 25):
                return vest
            if 25.2 <= u < 26 and z < 19:
                return shade(f.skin, .55)
        return shade(f.skin, .9 if z > 25 else .96)
    quilt(m, rows, ink)
    if woman:
        m.cord(vest, [chest(x, 7.4+.021*x*x, .1) for x in range(-24, 25, 2)], .5)
        for s in (-1, 1):
            m.cord(vest, [chest(s*x, z, .12) for x, z in ((24.6, -3), (24.4, 8), (23.8, 19), (23.6, 25))], [.5, .5, 1, .9])
            m.cord(shade(f.skin, .8), [chest(s*x, z, .1) for x, z in ((2, 23.2), (7, 24.6), (13, 25.4))], [.5, .6, .1])
    else:
        for s in (-1, 1):
            m.cord(shade(f.skin, .82), [chest(s*x, z, .1) for x, z in ((1.6, 19.4), (4.4, 24), (7.6, 29.4))], [.3, .8, .2])


def reuse(m, build, seen={}):
    """Copy a mesh that several takes share instead of sculpting it again."""
    key, sculpt = build
    if key not in seen:
        blank = type(m)()
        seen.clear()
        seen[key] = blank, sculpt(blank)
    model, result = seen[key]
    first, names = len(m.vertices), {slot: name for name, slot in model.materials.items()}
    m.vertices.extend(model.vertices)
    m.faces.extend(tuple(first+i for i in face) for face in model.faces)
    m.inks.extend(m.materials.setdefault(names[slot], len(m.materials)) for slot in model.inks)
    return result


def sitting(m, f, take, woman):
    """One of the six takes. The skull, ears and shoulders never change between them."""
    front = reuse(m, (f, lambda blank: head(blank, f, woman)))
    eyes(m, f, f.eyes[take], woman, front)
    mouth(m, f, f.mouths[take % 4], woman, front)
    hairdo(m, f, f.hair[take % 4], woman, front)
    m.fit(woman)
    shoulders(m, f, woman)
