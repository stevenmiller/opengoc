# SPDX-License-Identifier: GPL-3.0-or-later
"""Scenes for the front end: the leader's page and the flags beside his portrait."""
from functools import partial
from math import cos, pi, sin

from key_models import cord, curve, ink
import lieutenant as cast
from lieutenant import Dress, Look
from order_models import halo, person, wall
from scenes_boxes import surface

FLAGS = {'red': ('#b3120e', '#ff4a3c'), 'green': ('#0c6a26', '#3cc85c'), 'blue': ('#173a94', '#5c94f0'), 'gold': ('#c8740e', '#ffc85a')}


def _ring(x, z, r):
    black = ink('#17161a', .3)
    cord([(x+r*cos(2*pi*i/44), 0, z+r*sin(2*pi*i/44)) for i in range(44)], 1.75, black, None, closed=True, line=0)
    return black


def mars():
    """A gentleman. No ground: the plate shows through."""
    black = _ring(-3.4, -3.4, 7.2)
    cord([(1.8, 0, 1.8), (10.4, 0, 10.4)], 1.75, black, None, line=0)
    cord([(3.0, 0, 11.4), (11.4, 0, 11.4), (11.4, 0, 3.0)], 1.75, black, None, line=0)


def venus():
    black = _ring(0, 5.4, 7.2)
    cord([(0, 0, -1.8), (0, 0, -13.2)], 1.75, black, None, line=0)
    cord([(-5.4, 0, -7.6), (5.4, 0, -7.6)], 1.75, black, None, line=0)


def likeness():
    """The face alone, close up."""
    wall('#4a3426')
    halo(-6, 8, 18, '#a8845c', 15.9, .9)
    cast.light()
    look = Look(flesh='#e0a57c', lid='#bb7f5c', locks='#8a7a68', brows='#6a5a4c', hair='parted', gaze=1.0, smile=.8)
    _, root, top, cloth = cast.figure((0, 0, -11.4), 2.0, look, Dress('#4a4038', '#5a4f45', silk='#8a2a1c', chalk=''), turn=6, face=-13)
    cast.sides(cloth, root)
    wire = ink('#2a221c', .3)
    for s in (-1, 1):
        cord([(s*14.4+9.6*cos(2*pi*i/32), -41.5, 51.4+8.6*sin(2*pi*i/32)) for i in range(32)], 1.05, wire, top, closed=True, line=0)
        cord([(s*24, -41, 53), (s*34, -20, 55), (s*37, -2, 56)], .9, wire, top, line=0)
    cord(curve([(-5, -43, 53), (0, -46, 55), (5, -43, 53)], 4), .95, wire, top, line=0)


def turnout():
    """The whole man: hat, collar and coat."""
    wall('#fbf6ec', glow=.3)
    person((0, 0, 2.6), 5.0, '#26304e', shirt='#fbf6ea', tie='#a3241c', hat=('#7a4a2c', '#3a2218'), turn=(4, 0, -8), tilt=(4, 0, 0))


def silk(colour, side):
    """A flag drawn back behind the portrait: folds from the upper inner corner. The right one takes the light."""
    deep, sheen = FLAGS[colour]
    wall(deep, y=20)

    def drape(u, v):
        x, z = -17+34*u, -17+34*v
        fan = (x*side+20)/(1.35-.018*(z+17))    # the folds run together at the top
        return x, 2.6*sin(fan*.46+1.0)+.8*sin(fan*1.05)-.05*z, z

    surface(drape, 60, 60, ink(deep, .42, glow=.03 if side < 0 else .1), .2, 0)
    halo(12*side, -15, 15, '#120608', -9.2, .55 if side < 0 else .3)
    if side > 0:
        halo(-5, 9, 15, sheen, -9.1, .5)


BUILDERS = {'mars': mars, 'venus': venus, 'likeness': likeness, 'turnout': turnout,
            **{f'flag_{c}_{"left" if side < 0 else "right"}': partial(silk, c, side) for c in FLAGS for side in (-1, 1)}}
