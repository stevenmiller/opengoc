# SPDX-License-Identifier: GPL-3.0-or-later
"""Keys that move weapons and cars between the pool, a lieutenant and the market."""
import key_models as k
from key_models import ink, loft, plate
import order_models as o
from order_models import at, box, halo, shape, stroke, wall, wide
from scenes_boxes import dollar, rolled, surface


def _arrow(way, z=8.6, size=1.):
    pts = [(-13.0, -2.5), (3.4, -2.5), (3.4, -6.0), (13.2, 0), (3.4, 6.0), (3.4, 2.5), (-13.0, 2.5)]
    plate([(way*x*size, z+y*size) for x, y in pts], -14, 2.4, ink('#d8281a', .36, glow=.15), None, .6, segments=1, line=wide(.8))


def _ground():
    wall('#d8c6a4', glow=.15)
    halo(-6, 8, 20, '#f2e6c8', 15.9, .9)


def _weapon(way):
    _ground()
    # A long-barrelled service revolver in profile. Keep daylight between
    # the barrel and arrow, and leave the trigger guard open at icon scale.
    steel = ink('#536678', .28, .45)
    walnut = ink('#983f1b', .55)
    box(-13.6, 2, -2, 1.1, 0, steel, 2.8, .45, .75)
    box(-12.9, -10.9, .6, 2.2, 0, steel, 1.2, .25, .4)
    box(-10, -1, -3.2, -1.8, 0, '#242832', 2, .3)
    shape([(-3, 1), (7, 1), (10, 2.4), (9, -.4), (11, -3), (7, -6), (-3, -5)],
          0, steel, 3, .6, .75)
    stroke([(0, 0, -4), (1, 0, -8), (5, 0, -8), (7, 0, -4)], .85, '#20222a', soft=5)
    box(-3.3, 4, -5.1, 1.6, -2, steel, 3.6, .9, .55)
    for z in (-.3, -2.8):
        box(-2.7, 2.4, z-.55, z+.55, -4, '#222834', .4, .3)
    shape([(5, -4), (8.8, -2.6), (11, -4), (14, -12), (8, -13.5), (7, -8)],
          -1, walnut, 3.2, .8, .8)
    _arrow(way)


def arm():
    _weapon(1)


def disarm():
    _weapon(-1)


def _car(way):
    _ground()
    # Upright saloon: high roof, narrow bonnet, exposed wheels, sweeping
    # wings and a running board. The arrow alone changes direction.
    body = ink('#24526a', .34)
    black = ink('#15161c', .5)
    chrome = ink('#f3d99e', .24, .35)
    shape([(-13, -9), (-12, -2), (-10, 2.2), (1, 2.2), (3, -3),
           (12, -3.6), (12, -9)], 0, body, 5, .6, .65)
    box(-11.5, 2.2, 1.2, 3.1, 0, black, 6, .65)
    for x in (-10, -4.4):
        box(x, x+4, -3.5, .7, -2.8, '#d1edf6', .6, .3, .35, glow=.42)
    box(-6, 6, -10, -8.5, -3, black)
    box(10.7, 12.4, -8.4, -3.4, -3, chrome, 1.5, .25, .4)
    for x in (-9.4, 9.4):
        wheel = at(x, -3, -9.6, 1, (90, 0, 0))
        loft([(0, 0, 0, 3.8, 3.8), (2.4, 0, 0, 3.8, 3.8)], black, wheel, line=wide(.6))
        loft([(2.4, 0, 0, 1.9, 1.9), (3, 0, 0, 1.6, 1.6)], chrome, wheel, line=0)
        stroke([(x-4.6, -4, -9), (x-3, -4, -5.8), (x, -4, -5),
                (x+3, -4, -5.8), (x+4.6, -4, -9)], .9, black, soft=4)
    k.ball((12.7, -4.8, -4.4), (1.5, 1.3, 1.6), ink('#fff4c4', .2, glow=.5), line=wide(.45))
    _arrow(way)


def lend():
    _car(1)


def reclaim():
    _car(-1)


def _list(with_price):
    """The stock list, its corner turning over, and a pointer to the other side."""
    wall('#a89c84')
    halo(-4, 6, 20, '#d0c4a8', 15.9, .9)
    bend = rolled((-9.0, -10.4), 218, 2.6)
    page = lambda u, v: bend(-11.4+22.8*u, 4, 14.0-28.0*v)
    surface(page, 34, 34, ink('#f4efe0', .8, glow=.25), .3, .6)
    for i in range(6 if not o.small else 4):
        z = 10.0-i*(3.6 if not o.small else 5.2)
        box(-8.4, -1.4-(i % 2)*1.6, z-.7, z+.5, 3.2, '#8a8676', .3, 0)
        box(4.8, 8.4, z-.7, z+.5, 3.2, '#8a8676', .3, 0)
    if with_price:
        dollar((-1.0, 3.4), 8.6, ink('#c85a4c', .6, glow=.2), line=.3, y=0)
    point = at(3.6, -8, -1.0, 1, (0, -45, 0))
    plate([(-15.4, 0), (-6.6, 7.2), (-6.6, 3.2), (7.4, 3.2), (7.4, -3.2), (-6.6, -3.2), (-6.6, -7.2)], -1, 2.4, ink('#d8201a', .36, glow=.15), point, .7,
          segments=1, line=wide(.9))


def stocklist():
    _list(False)


def selloff():
    _list(True)


BUILDERS = {fn.__name__: fn for fn in (arm, disarm, lend, reclaim, stocklist, selloff)}
