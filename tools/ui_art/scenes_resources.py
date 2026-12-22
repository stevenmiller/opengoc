# SPDX-License-Identifier: GPL-3.0-or-later
"""Keys that move weapons and cars between the pool, a lieutenant and the market."""
import key_models as k
from key_models import ink, loft, plate
import order_models as o
from order_models import at, box, halo, shape, tommy, wall, wide
from scenes_boxes import dollar, rolled, surface


def _arrow(way, z=8.6, size=1.):
    pts = [(-13.0, -2.5), (3.4, -2.5), (3.4, -6.0), (13.2, 0), (3.4, 6.0), (3.4, 2.5), (-13.0, 2.5)]
    plate([(way*x*size, z+y*size) for x, y in pts], -14, 2.4, ink('#d8281a', .36, glow=.15), None, .6, segments=1, line=wide(.8))


def _ground():
    wall('#d8c6a4', glow=.15)
    halo(-6, 8, 20, '#f2e6c8', 15.9, .9)


def _weapon(way):
    _ground()
    tommy((-.6, 0, -3.0), 3.3, (0, -34, 0), line=.7)
    _arrow(way)


def arm():
    _weapon(1)


def disarm():
    _weapon(-1)


def _car(way):
    _ground()
    car = at(0, 0, -7.4, .98, (0, 0, -7))
    body, black, chrome = ink('#4c5648', .3), ink('#17181c', .5), ink('#d8dde0', .2, .4)
    shape([(-14, -2.4), (14, -2.4), (14.2, 2.4), (7.0, 3.6), (4.6, 10.4), (-8.6, 10.4), (-10.4, 3.4), (-14, 2.6)], -3, body, 7, .9, .7, car)
    for x0, x1 in ((-8.0, -2.4), (-1.0, 4.0)):
        box(x0, x1, 4.0, 9.0, -3.5, '#d2e4ea', .5, .3, .4, car, glow=.35)
    for x in (-8.6, 8.8):
        loft([(0, 0, 0, 4.0, 4.0), (2.4, 0, 0, 4.0, 4.0)], black, at(x, -3.0, -2.6, 1, (90, 0, 0), car), line=wide(.6))
        loft([(2.4, 0, 0, 2.0, 2.0), (2.9, 0, 0, 1.6, 1.6)], ink('#c8541c', .4), at(x, -3.0, -2.6, 1, (90, 0, 0), car), line=0)
    box(-13.6, 13.8, -2.6, -1.0, -3.4, chrome, 1, .3, .35, car)
    k.ball((13.8, -3.2, 2.0), (1.3, 1.2, 1.3), ink('#fff4c4', .2, glow=.5), car, line=wide(.4))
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
        dollar((-1.0, 3.4), 8.6, ink('#c85a4c', .6, glow=.2), width=1.1, line=.3, y=0)
    point = at(3.6, -8, -1.0, 1, (0, -45, 0))
    plate([(-15.4, 0), (-6.6, 7.2), (-6.6, 3.2), (7.4, 3.2), (7.4, -3.2), (-6.6, -3.2), (-6.6, -7.2)], -1, 2.4, ink('#d8201a', .36, glow=.15), point, .7,
          segments=1, line=wide(.9))


def stocklist():
    _list(False)


def selloff():
    _list(True)


BUILDERS = {fn.__name__: fn for fn in (arm, disarm, lend, reclaim, stocklist, selloff)}
