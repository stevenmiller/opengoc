# SPDX-License-Identifier: GPL-3.0-or-later
"""Classic (study B) portrait mesh. Coordinates precede layout.fit."""
from dataclasses import dataclass
from math import cos, exp, pi, sin, sqrt, tau

if __package__:
    from . import layout
else:
    import layout


HAIR = ('291b19', '59372b', '341e19', 'ad7e4b', '673126', '21191b')
INK = '201417'
GOLD = 'dfad57'


def shade(colour, factor):
    return bytes(min(255, round(c * factor)) for c in bytes.fromhex(colour)).hex()


@dataclass(frozen=True)
class Features:
    fullness: float = 0
    jaw: float = 0
    nose: float = 0
    tilt: float = 0
    smile: float = 0
    hairline: float = 0


def smooth(rings, steps=5):
    """Cubic through the control rings, including the rounded ends."""
    for i, (a, b) in enumerate(zip(rings, rings[1:])):
        p, q = rings[max(i-1, 0)], rings[min(i+2, len(rings)-1)]
        for j in range(steps):
            t = j / steps
            yield tuple(x + t*(y-x) + .5*t*(1-t)*((1-t)*(2*x-y-u) + t*(2*y-x-v))
                        for u, x, y, v in zip(p, a, b, q))
    yield rings[-1]


def head(m, f, skin, woman, age, broad):
    chin = 23.5 - .58*f.jaw
    jaw = 13.5 - .7*woman + .7*f.jaw
    cheek = 15.9 + .58*f.fullness
    rings = list(smooth([
        (chin, .1, .1, -9), (chin+.55, 3.6, 4, -8.8), (chin+2.1, 7+.4*f.jaw, 8, -6),
        (chin+5.6, jaw*.8, 11.4, -2.7), (34, jaw, 13.8, -.4),
        (39, .33*jaw + .67*cheek, 15.7, .8),
        (44, cheek, 17, 1.9), (49, 15.45, 17.5, 2.3), (55, 15.9, 17.7, 2.1),
        (61, 14.6, 16, 2), (66, 11.25, 12, 2), (69, 7, 7.75, 2),
        (70.4, 3, 3.5, 2), (70.8, .1, .1, 2)], 9))
    wing = 2.32 + .42*broad + .5*f.nose - .25*woman
    tip = 39.3 - .7*age + .3*woman
    eye = 6.9 + .16*f.fullness

    def relief(x, z):
        u = abs(x)

        def pad(cx, cz, w, h):
            return exp(-((u-cx)/w)**2 - ((z-cz)/h)**2)

        # Recess the orbit under one flowing brow; soften the rim into the
        # cheek. The cheekbone is widest just outside the pupil.
        depth = 1.65*pad(eye, 47.1, 4.7, 3.35) - (1.4-.55*woman)*pad(6.5, 51.6, 6.3, 2.4)
        depth -= 1.9*pad(9.7, 42, 5.7, 4.7) + .66*pad(eye, 45.4, 3.65, 1.3)
        depth += (.65-.46*f.fullness)*pad(11, 36.4, 4, 4.5) + .58*age*pad(7, 44.2, 3.5, .7)
        # Radix, tip, alae and the soft turn underneath the nose.
        depth -= (4.2-.7*woman)*pad(0, 44, 2.5+.12*f.nose, 7.3)
        depth -= (3.6+.4*age)*pad(0, tip, wing, 2.2) + 2.6*pad(wing+.2, tip-.6, 1.45, 1.5)
        depth += .63*pad(0, tip-2.4, 2.6, .85) + .42*pad(0, 35.5, .7, 1.3)
        # Two cheek pads around a short muzzle, tapering into the chin.
        depth -= 1.67*pad(0, 33.5, 7, 3.45) + 1.35*pad(0, chin+3.3, 5.4, 2.8)
        depth += .6*pad(0, 29.7, 3.8, 1.1) + .56*pad(5.6, 32.5, .85, 1.45)
        depth += (.48+.53*age)*pad(5.2+.44*(36-z), 35, 1.1, 4.4)
        return depth

    def surface(x, y, z, angle):
        return x, y + relief(x, z)*min(1, max(0, 2*cos(angle))), z

    def front(x, z, lift=0):
        for a, b in zip(rings, rings[1:]):
            if z <= b[0]:
                t = (z-a[0]) / (b[0]-a[0])
                w, d, y = (u+t*(v-u) for u, v in zip(a[1:], b[1:]))
                return x, y - d*sqrt(max(0, 1-(x/w)**2)) + relief(x, z) - lift, z
        raise ValueError(z)

    m.loft(skin, rings, surface, 128)
    for s in (-1, 1):
        m.cord(shade(skin, .37), [front(s*(wing+.85*t), tip-1.33+.36*t, .14)
                                 for t in (-1, 0, 1)], [.1, .46, .08])
        # Helix, recessed bowl and tragus, with the lobe turned in.
        def rim(x, y, z, t):
            return x + s*(16 + .15*(z-45)), y - 1, z
        m.loft(shade(skin, .94), smooth([(38.2, .2, .2, 0), (39.8, 1.65, 1.4, 0),
               (45, 2.35, 1.9, 0), (49, 2.05, 1.6, 0), (50.1, .2, .1, 0)]), rim)
        m.cord(shade(skin, .62), [(s*x, -2.75, z) for x, z in
               [(16.1, 41), (16.6, 44), (17.6, 47.7), (16.3, 48.2)]], [.05, .61, .4, .16])
        m.bead(skin, s*15.8, -3, 43.9, .5, .45, 1.2)
        if woman:
            m.bead(GOLD, s*15.6, -3, 39.2, 1.25, .85, 1.5)
    if age:
        for z in (55, 57.7):
            m.cord(shade(skin, .83), [front(x, z+.014*x*x, .04) for x in range(-8, 9)], .14)
    return front, eye


def eyes(m, f, k, woman, hair, skin, front, eye):
    opening = (1.24, 1.3, 1.01, 1.37, 1.2, 1.24)[k] + .17*woman + .15*f.smile
    iris = ('422c20', '3b4e55', '5e3a24', '50573c', '493522', '473930')[k]
    for s in (-1, 1):
        upper, lower, fold, brow, middle = [], [], [], [], []
        for j in range(25):
            u = j/12 - 1
            t = j/24
            x = s*(eye + 3.45*u)
            z = 47 + (.16+.18*woman)*u
            arch = (1-u*u)*(1-.13*u)
            upper.append(front(x, z+opening*arch, .25))
            lower.append(front(x, z-.7*opening*arch, .24))
            middle.append(front(x, z, .19+.67*arch))
            fold.append(front(x, z+opening*arch+.83, .09))
            h = 50.2 + (1.24+.48*woman)*sin(pi*t) + (.35*(k%3-1)+.28*woman-.55*f.smile)*u
            brow.append(front(s*(2.8+9.5*t), h+f.tilt*s*9, .28))
        m.patch([lower, middle, upper], 'cbbcaf')
        # Sunken upper lids hide the top of each iris. A small catchlight
        # survives reduction better than an exposed white eyeball.
        x, y, z = front(s*eye, 47.15, .98)
        m.bead(iris, x, y, z, 1.38, .48, opening)
        m.bead(INK, x, y-.44, z, .91, .18, .91*opening)
        m.bead('fff2d8', x-.43, y-.59, z+.34, .39, .18, .32)
        taper = [max(.04, sin(pi*j/24)**.6) for j in range(25)]
        m.cord(shade(skin, .69), fold, [.19*r for r in taper])
        m.cord(shade(skin, .86), lower, [.25*r for r in taper])
        m.cord(INK if woman else '47302a', upper, [(.51 if woman else .39)*r for r in taper])
        thickness = .72 if woman else .94 + .1*f.jaw
        m.cord(shade(hair, .68), brow, [thickness*r**.42*(1-.58*j/24) for j, r in enumerate(taper)])
        if k >= 4:
            rim = [(s*eye + 5.3*cos(t), -19.5, 47 + (4 if k == 4 else 3.25)*sin(t))
                   for t in (j*tau/40 for j in range(41))]
            m.cord('714428' if k == 4 else INK, rim, .39 if k == 4 else .54)
            m.cord(INK, [(s*12, -19, 47.2), (s*16, -5, 48)], .38)
    if k >= 4:
        m.cord(INK, [(-2, -19.5, 47), (0, -20.5, 48.4), (2, -19.5, 47)], .43)


def lips(m, f, k, skin, hair, woman, front, moustache=False):
    red = 'a92b38' if woman else shade(skin, .79)
    width = 5.85 + .24*f.fullness + .28*woman
    for s in (-1, 1):
        top, seam, bottom = [], [], []
        for i in range(17):
            t = i/16
            x = s*width*t
            arc = ((.8, -.45, .13, -.36)[k] + 1.2*f.smile)*t*t
            z = 32.65 + arc + s*t*(.14+f.smile*.35) - .17*sin(t*pi)
            plump = (1-t*t)*(1+.32*woman)
            top.append(front(x, z + (.86+.4*sin(t*tau))*plump, .13))
            seam.append(front(x, z, .24+.74*plump))
            bottom.append(front(x, z-1.12*plump, .18))
        m.patch([bottom, seam], shade(red, 1.15))
        m.patch([seam, top], red)
        m.cord('602b2a', seam, .22)
        m.bead(shade(skin, .58), *seam[-1], .37, .28, .48)
        if moustache:
            heavy = max(0, f.jaw*.155)
            m.cord(hair, [front(s*x, z, .78) for x, z in
                   ((.1, 34.5), (2, 34.4), (4.6, 34), (6.1, 33.5), (7, 31.7 if k == 3 else 33.3))],
                   [.28, .75+heavy, .86+heavy, .65+heavy, .13])


def hairdo(m, f, k, colour, woman, age):
    # A continuous cap with comb channels sweeping back from a side part.
    # Roll the sides down over the temples, leaving room for the ears.
    colour = 'hair:' + colour
    direction = 1 if k % 2 else -1
    rows = []
    for i in range(25):
        t = i/24
        row = []
        for j in range(128):
            angle = tau*j/128
            a, b = sin(angle), cos(angle)
            # Comb across the forehead, not straight up the dome. Let
            # several broad waves catch the key even at 64 pixels.
            sweep = direction*(.24+.06*k)*sin(pi*t)
            comb = angle + sweep
            part = exp(-((sin(comb)-.49*direction)/.09)**2)*max(b, 0)
            edge = 61.5 + 2.2*age + f.hairline - (10+3*woman)*(1-b) - 4*a*a
            edge += 1.3*direction*a - (1.3+.43*f.hairline)*cos(5*angle+k)
            # Leave clear skin around the independent eye and brow cuts.
            if b > 0:
                edge = max(edge, 56 - 76*max(0, abs(a)-.78))
            lat = (edge-55)/18
            arc = lat + (pi/2-lat)*t
            wave = .55*cos(14*comb) + .19*cos(29*comb+k) - 1.15*part
            radius = (1+.02*woman)*cos(arc)
            x = (17+wave)*a*radius - direction*1.15*t
            y = 2 - (19+wave)*b*radius
            z = 55 + (18.4+woman-age)*sin(arc) + (1-a*direction+.65*wave)*sin(pi*t)
            row.append((x, y, z))
        rows.append(row)
    # Roll the leading edge into the scalp so the part casts a narrow shadow.
    rows.insert(0, [(.78*x, .76*y, z+.85) for x, y, z in rows[0]])
    m.patch(rows, colour, True)
    for side in (-1, 1):
        if woman:
            end = (20, 31, 25, 17)[k]

            def curl(x, y, z, t):
                # Curl out at the collar. If the long first cut crosses into
                # the neck mask, it leaves dark strips under a shorter bob.
                sweep = .86*sin(z*.34+k) - .36*max(0, z-54) + .05*max(0, 38-z)
                return x + side*(16.4+sweep), y+.53*sin(7*t+z*.34), z
            m.loft(colour, smooth([(end, .2, .2, 0), (end+1.7, 4.5, 6, 0), (end+6, 5, 8, 0),
                   (46, 5.35, 10, 0), (56, 4.2, 9, 0), (63, 3, 6, 0), (68, .2, .2, 0)]), curl, 48)
        else:
            m.bead(colour, side*15, -3, 53.5, 1.28, 5, 6)


def sitting(m, number, take, f=Features(), tint=None, moustache=False):
    """All six takes share the same skull. Only the study varies its features."""
    woman = layout.female(number)
    skin = layout.complexion(number)
    age = number % 5 == 2 or number % 11 == 5
    k = take % 4
    hair = ('afa599', '655e5b', '84817a', '56483f')[k] if age else HAIR[(number+k) % len(HAIR)]
    front, eye = head(m, f, skin, woman, age, take % 2)
    if tint:
        tint(skin, woman, age)
    eyes(m, f, take, woman, hair, skin, front, eye)
    lips(m, f, k, skin, hair, woman, front, moustache)
    hairdo(m, f, k, hair, woman, age)
    # Turn slightly into the light without moving the neck or clothing.
    m.vertices = [(x*cos(f.tilt)-y*sin(f.tilt), x*sin(f.tilt)+y*cos(f.tilt), z)
                  for x, y, z in m.vertices]
    neck = [(7, .1, 1, 0), (12, 11, 9, 1), (20, 7.5, 9, 2), (35, 8.4, 10, 2)] if woman else [
        (15.7, .1, 1, 0), (17.7, 8, 7, 1), (20.6, 10.7, 9, 1),
        (25, 9.35+.4*f.jaw, 9, 2), (34, 10.1+.55*f.jaw, 10, 3)]
    m.loft(shade(skin, .88), smooth(neck, 7))
    m.fit(woman)
