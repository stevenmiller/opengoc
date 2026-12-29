# SPDX-License-Identifier: GPL-3.0-or-later
"""Scenes for the City Plan's tool column: one object each, on a street map or plain sky."""
from math import cos, pi, sin

import key_models as k
from key_models import cord, curve, ink, plate
import order_models as o
from order_models import at, blob, box, halo, look, person, shape, wall, wide
from scenes_boxes import dollar, round_plate, spike

SKIN, WHITE = o.SKIN, o.WHITE
STEEL = ((.05, '#23282e'), (.36, '#5c6872'), (.62, '#a4b2bc'), (.86, '#e6eef2'), (.97, '#ffffff'))
BRASS = ((.05, '#5e3e12'), (.34, '#a87428'), (.58, '#dca840'), (.84, '#f8e09a'), (.97, '#fffbe6'))


stone = None  # the toolbars set these pictures on their own ground, without the blue


def sky(base, *lights):
    if stone:
        stone()
        return
    wall(base[0], glow=base[1])
    for light in lights:
        halo(*light)


def on_stone(ground, name):
    global stone
    stone = ground
    try:
        {**BUILDERS, 'bounds_on': lambda: bounds('#e8281a')}[name]()
    finally:
        stone = None


def streets(pitch=6.6, dx=0., dz=0., block='#ab8570', road='#f2cda6', skip=lambda x, z: False):
    """The city from above: brown blocks between sandy streets."""
    wall(road, glow=.22)
    r = pitch*.30
    for i in range(-3, 4):
        for j in range(-3, 4):
            x, z = i*pitch+dx, j*pitch+dz
            if not skip(x, z):
                box(x-r, x+r, z-r, z+r, 14, block, 1.4, .2)


def revolver(where, scale, turn, parent=None, line=.5):
    """Muzzle along -X, so that the grip hangs at the lower right."""
    root = at(*where, scale, turn, parent)
    steel, grip = k.foil(*STEEL), ink('#7a3f1c', .4)
    box(-6.6, .4, .75, 2.05, -.6, steel, 1.2, .3, line, root)
    box(-5.4, .4, -.15, .75, -.5, steel, 1.0, .2, line, root)
    box(-6.2, -5.6, 2.0, 2.7, -.3, steel, .6, .1, line*.6, root)
    plate([(.2, 2.3), (4.6, 2.3), (5.4, 1.2), (5.0, -1.4), (.2, -1.4)], -.7, 1.4, steel, root, .3, line=wide(line))
    plate([(.7, 1.9), (3.7, 1.9), (3.7, -1.1), (.7, -1.1)], -1.3, 2.6, steel, root, .5, line=wide(line))
    for z in (-.35, .5, 1.3) if not o.small else (.4,):
        box(.9, 3.5, z-.14*o.unit, z+.14*o.unit, -1.45, '#1a1e24', .3, 0, 0, root)
    plate([(4.8, 1.6), (6.6, 2.9), (6.9, 2.4), (5.6, .7)], -.4, .8, steel, root, .1, line=wide(line*.7))
    plate([(3.6, -.6), (5.6, .6), (8.0, -5.4), (7.4, -6.4), (4.8, -6.2)], -.8, 1.6, grip, root, .4, line=wide(line))
    cord(curve([(1.4, 0, -1.4), (1.9, 0, -3.0), (3.4, 0, -3.2), (4.4, 0, -1.8)], 6), .32, steel, root, line=wide(line*.7))
    cord([(2.7, 0, -1.4), (2.9, 0, -2.5)], .26, steel, root, line=0)
    return root


def minus():
    k.plus(o.small, minus=True)


def spot():
    """Find the headquarters: its badge with the pistol, as on the map, and a red pointer."""
    wall('#7f9c3a')
    halo(8, 12, 16, '#a8bc58', 15.9, .8)
    round_plate(-3.6, 2.4, 13.6, 8, '#6a5420', 2, .6, .7)
    round_plate(-3.6, 2.4, 12.2, 7, '#f2cc2c', 1.4, .8, .3, glow=.2)
    halo(-7, 8, 10, '#fff2a0', 6.8, .9)
    revolver((-2.6, -1, 5.0), 1.8, (0, 0, 0), line=.6)
    arrow = at(3.6, -9, -3.6, 1, (0, 45, 0))
    plate([(0, 0), (8.4, 7.4), (8.4, 3.0), (22, 3.0), (22, -3.0), (8.4, -3.0), (8.4, -7.4)], -1, 2.6, ink('#e0281a', .36, glow=.12), arrow, .8, segments=1,
          line=wide(.9))


def bounds(red=None):
    red = red or ('#e08c74' if stone else '#d8432c')
    streets(5.4, block='#dca888' if not stone else '#e8c09c', road='#fbe4bc')
    turf = [(-12.2, -6.8), (-12.2, 9.4), (-4.0, 9.4), (-4.0, 12.2), (9.4, 12.2), (9.4, -1.4), (4.0, -1.4), (4.0, -12.2), (-6.8, -12.2), (-6.8, -6.8), (-12.2, -6.8)]
    red = ink(red, .5, glow=.2)
    for (x0, z0), (x1, z1) in zip(turf, turf[1:]):
        w = .8*o.unit**.5
        box(min(x0, x1)-w, max(x0, x1)+w, min(z0, z1)-w, max(z0, z1)+w, 11, red, 1.4, .1, .15)


def person_():
    streets(6.6, 1.6, 2)
    person((0, 0, 4.0), 5.0, '#6a6a2c', hat=('#7a7430', '#c8641c'), turn=(4, 0, 22), tilt=(4, 0, 0), tie='#8c2a1c')


def _temple(sign):
    look(3)
    sky(('#4a7fa8', .1), (0, 4, 20, '#8fc0de', 15.9, .8))
    marble, lit, shade = '#ead9b8', '#fbf0d6', '#b8a07c'
    box(-40, 40, -40, -12.0, 8, '#d9c49c', 2, .2)
    box(-14.4, 14.4, -13.0, -10.8, 2, lit, 6, .3, .5, glow=.1)
    box(-13.0, 13.0, -10.8, -8.6, 3, marble, 5, .3, .4)
    box(-11.6, 11.6, -8.6, 5.0, 7, shade, 2, .1)
    for x in (-10.8, -6.2, 6.2, 10.8):
        cord([(x, 3, -8.6), (x, 3, 4.6)], 1.35, ink(lit, .7, glow=.12), None, line=wide(.45))
        box(x-1.8, x+1.8, 3.8, 5.0, 1.4, lit, 3, .2, .3)
    box(-13.4, 13.4, 5.0, 7.4, 1, marble, 6, .3, .5, glow=.1)
    plate([(-14.6, 7.2), (14.6, 7.2), (0, 14.4)], 0, 6, ink(lit, .7, glow=.12), None, .5, line=wide(.6))
    plate([(-9.6, 8.4), (9.6, 8.4), (0, 12.8)], -.5, 1, ink('#c9a880', .8), None, .2, line=0)
    if sign:
        box(-5.0, 5.0, -8.6, 4.8, 3, '#f8e8c4', 1, .1, .2, glow=.2)
        dollar((0, -1.8), 6.0, ink('#3a1a10', .5), width=.82, line=.05, y=-6)
    else:
        box(-2.4, 2.4, -8.6, .6, 6, '#5a3420', 1, .1, .4)
        plate([(-3.4, .4), (3.4, .4), (0, 3.2)], 5, 1.4, ink(lit, .7), None, .1, line=wide(.3))


def bank():
    _temple(True)


def hall():
    _temple(False)


def value():
    """What a district is worth: its streets, an amber line round it, and a small sign on the plan."""
    streets(5.4, block='#d8a888' if not stone else '#e2b894', road='#fbe4bc')
    amber = ink('#e8981c' if not stone else '#d0a050', .45, glow=.2)
    w, s = .55*o.unit**.5, 10.8
    for x0, x1, z0, z1 in ((-s, s, s, s), (-s, s, -s, -s), (-s, -s, -s, s), (s, s, -s, s)):
        box(x0-w, x1+w, z0-w, z1+w, 11, amber, 1, .1, .1)
    box(-4.4, 4.4, -7.0, 7.0, 10, '#fbe8c4', 1, .1, 0, glow=.2)
    dollar((0, 0), 6.0, ink('#3a1a10' if not stone else '#6a5a1c', .5), width=.82, line=.05, y=2)


def shield():
    gold = k.foil(*BRASS)
    crest = [(-9.6, 7.6), (-6.4, 9.6), (-3.4, 12.6), (0, 14.2), (3.4, 12.6), (6.4, 9.6), (9.6, 7.6), (7.0, 5.2), (-7.0, 5.2)]
    plate(crest, -1, 2, gold, None, .6, line=wide(.7))
    outline = [(-6.6, 5.8), (6.6, 5.8), (11.6, .6), (10.4, -6.2), (4.6, -11.6), (0, -14.0), (-4.6, -11.6), (-10.4, -6.2), (-11.6, .6)]
    plate(outline, -2, 2.4, gold, None, .9, line=wide(.8))
    round_plate(0, -2.6, 7.2, -3, '#8a5a18', 1, .3, .3)
    spike(0, -2.6, 5, 7.0, 2.9, -4, '#fff0b4', pi/2, .4, glow=.35)


def police():
    sky(('#2f6a94', 0), (0, 0, 20, '#7fb6d8', 15.9, .9))
    shield()


def clenched(root, flesh, lit):
    """A raised fist from the palm side: little finger at the left, the thumb folded over the first two fingers.

    The thumb grows out of its own mound in the heel of the hand, bends at the knuckle and ends in a round tip.
    """
    k.fuse([k.ball((-.4, 0, -3.0), (9.4, 6, 7.8), flesh, line=0), k.ball((.6, 0, -9.0), (6.4, 5, 6.2), flesh, line=0),
            k.ball((4.6, -2.6, -6.6), (5.0, 4.8, 5.2), flesh, line=0), cord([(.8, 0, -8), (.8, 0, -20)], 5.8, flesh, line=0)],
           .4, flesh, root, line=wide(.7), soften=10)
    for x, z, r in ((-7.2, 3.4, 2.3), (-2.9, 4.8, 2.55), (1.9, 5.3, 2.7), (6.7, 4.6, 2.65)):
        cord(curve([(x, -1, z-2), (x, -4.4, z+2.2), (x, -8.2, z+1.2), (x+.2, -8.8, z-2.8), (x+.3, -6.4, z-5.0)], 8), lambda t, r=r: r-.3*t, lit, root,
             line=wide(.6))
    girths = (2.8, 3.0, 2.8, 2.55, 2.5, 2.5, 2.15)

    def girth(t):
        n = min(int(t*6), 5)
        return girths[n]+(girths[n+1]-girths[n])*(t*6-n)
    path = curve([(3.6, -1.6, -8.8), (6.7, -6.2, -6.3), (6.5, -9.9, -3.5), (3.2, -11.8, -2.0), (-.6, -12.0, -1.7)], 8)
    k.fuse([cord(path, girth, lit, line=0), k.ball((-1.0, -12.0, -1.7), (2.3, 2.1, 2.1), lit, line=0)], .25, lit, root, line=wide(.6), soften=4)
    if not o.small:
        k.ball((-1.2, -13.9, -1.5), (1.45, .5, 1.15), ink('#f6d0a8', .5, glow=.3), root, line=0)


def fist():
    wall('#3f78a8')
    halo(-4, 6, 20, '#86bce0', 15.9, .9)
    clenched(None, ink('#cf8f62', .6, glow=.18), ink('#e0a878', .6, glow=.2))


def gun():
    sky(('#3f78a8', 0), (-4, 6, 20, '#86bce0', 15.9, .9))
    revolver((-1.6, 0, 1.0), 1.95, (0, 0, 0), line=.7)


def paper():
    sky(('#3f78a8', 0), (-8, 8, 20, '#86bce0', 15.9, .9))
    for j, (dx, a) in enumerate(((2.4, 7), (1.0, 3), (0, -2))):
        leaf = at(dx, 4-j*1.4, -.6, 1, (0, a, 0))
        box(-9.8, 9.8, -16, 13.2, 0, '#fbf6e2' if j == 2 else '#d8d2ba', .7, .2, .6, leaf, glow=.25)
    ink_, grey = '#3a3a38', '#8d8d80'
    box(-8, 8, 9.2, 11.8, -.6, ink_, .4, 0, 0, leaf)
    box(-8, .8, .6, 7.4, -.6, '#6c7068', .4, .1, .2, leaf)
    round_plate(-3.6, 4.6, 1.9, -1.2, '#d8d2ba', .4, 0, 0, leaf)
    box(-6.6, -.6, .8, 2.8, -1.2, '#d8d2ba', .4, 0, 0, leaf)
    for i in range(4 if not o.small else 3):
        z = 6.6-i*(1.9 if not o.small else 2.6)
        box(2.4, 8, z-.55, z+.45, -.6, grey, .4, 0, 0, leaf)
    for i in range(6 if not o.small else 4):
        z = -1.6-i*(2.2 if not o.small else 3.2)
        for x0, x1 in ((-8, -1), (1, 8)):
            box(x0, x1, z-.55*o.unit**.4, z+.5*o.unit**.4, -.6, grey, .4, 0, 0, leaf)


def broom():
    streets(6.6, .6, 0, skip=lambda x, z: x < 1 and z > -2 and x+z > -9)
    root = at(4.2, -4, -4.6, 1, (0, -41, 0))
    cord([(0, 0, 3), (0, 0, 30)], 1.25, ink('#a8622c', .45), root, line=wide(.6))
    box(-7.4, 7.4, .4, 4.0, -1.8, '#c47a3c', 3.6, .8, .7, root)
    box(-6.8, 6.8, -4.0, .6, -1.5, '#8d8a34', 3.0, .3, .6, root)
    for i in range(6):
        x = -5.6+i*2.24
        box(x-.2, x+.2, -3.9, .2, -1.7, '#5e5c1e', .3, 0, 0, root)
    for x, z, r in ((-1.4, -9.4, 1.0), (1.4, -12, .8), (-4.0, -7.4, .7)):
        blob((x, -4, z), r, '#e8c89c', line=.25)


BUILDERS = {fn.__name__.rstrip('_'): fn for fn in (minus, spot, bounds, person_, bank, value, police, fist, hall, gun, paper, broom)}
