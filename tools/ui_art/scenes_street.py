# SPDX-License-Identifier: GPL-3.0-or-later
"""Scenes for the street, plan and rooftop toolbars, the popups, the message log and the prompts.

They print at twenty pixels and less, so each holds one object and few tones.
"""
from functools import partial
from math import cos, pi, sin
from pathlib import Path
import sys

import key_models as k
from key_models import ball, cord, curve, fuse, ink, loft, plate
import order_models as o
from order_models import arm, at, blob, box, dim, halo, hand, lamp, look, person, shape, shoe, stroke, tommy, trouser, wall, wide
from scenes_boxes import dollar, round_plate, spike
import scenes_city as city
from scenes_city import BRASS, STEEL, revolver, streets

sys.path.append(str(Path(__file__).resolve().parents[1]/'blender'))
import pistol

SAND, RED = '#d8bf8a', '#e0281a'
GANG = {'red': '#f0281c', 'green': '#24d420', 'blue': '#6cb0dc', 'gold': '#ff9420'}


# The worn stone of the resting keys, and the bright grounds of a list that still slows the clock.
GROUNDS = {'stone': ('#cbbd90', '#fff6cc', '#857648'), 'orange': ('#f07a18', '#ffd040', '#d8380c'), 'blue': ('#2c62b4', '#7cc4e8', '#143a8c')}
ground = 'stone'


def _sand():
    base, light, shade = GROUNDS[ground]
    if ground == 'stone':
        wall(base)
        halo(-13, 6, 19, light, 15.9, .95)
        halo(15, 12, 16, shade, 15.8, .7)
        halo(11, -14, 15, shade, 15.7, .75)
    else:
        wall(shade, glow=.15)
        halo(0, 0, 21, base, 15.9, 1.)
        halo(0, 0, 12, light, 15.8, .8)


def on_ground(name, build):
    """The same picture on another ground."""
    global ground
    ground = name
    try:
        build()
    finally:
        ground = 'stone'


def blank():
    """A key with nothing on it: the view on show, and an action that is not to be had."""
    _sand()


def _arrow(x, z, angle, size=1., colour=RED, y=-8, line=.7):
    """A stubby arrow whose tip is at x, z. Zero degrees points right."""
    root = at(x, y, z, size, (0, -angle, 0))
    plate([(0, 0), (-6.4, 6.0), (-6.4, 2.6), (-12, 2.6), (-12, -2.6), (-6.4, -2.6), (-6.4, -6.0)], -1, 2, ink(colour, .4, glow=.14), root, .6, segments=1,
          line=wide(line))


# --- toolbar ---------------------------------------------------------------

PALE, OLIVE = '#f4e6c2', '#8a7a34'


def halt():
    _sand()
    hand((0, -2, -3.4), 6.4, (0, -90, 0), skin=PALE, curl=(.04,)*4, thumb=(38, .5), raised=True, cuff=None, line=.75)


def onward():
    """The hand drops: carry on."""
    _sand()
    hand((-.6, -2, 2.0), 5.6, (0, 206, 0), skin=PALE, curl=(.1,)*4, thumb=(50, .5), spread=2, flip=-1, cuff='#fffaf0', sleeve=PALE, line=.6)


def query():
    _sand()
    gold = ink('#86701c', .5, glow=.1)
    path = curve([(-6.6, 0, 6.0), (-5.0, 0, 10.6), (0, 0, 12.4), (5.4, 0, 10.0), (6.4, 0, 5.6), (3.4, 0, 2.0), (.4, 0, -1.0), (0, 0, -4.4)], 8)
    cord(path, 2.5, gold, None, line=wide(.4))
    ball((0, 0, -10.8), (2.7, 2.4, 2.7), gold, None, line=wide(.4))


def _glass():
    """The magnifier, thin and pale; whatever is modelled inside its ring lies further back."""
    olive = ink('#8c7a48', .5, glow=.1)
    cord([(4.0, -4, -3.4), (13.4, -5, -12.8)], 1.7, olive, None, line=wide(.4))
    cord([(-2.6+8.8*cos(2*pi*i/44), -4, 3.4+8.8*sin(2*pi*i/44)) for i in range(44)], .85, ink('#d2c092', .5, glow=.15), None, closed=True, line=wide(.4))


BRICK = ('#8c6848', '#ee1c10')  # what the lens shows, at rest and when its view is chosen


def _lens(half, on):
    _sand()
    round_plate(-2.6, 3.4, 8.6, 4, '#fdf0d2', 1, .2, glow=.35)
    box(-2.6-half, -2.6+half, 3.4-half, 3.4+half, 2, BRICK[on], 1, .2, 0, glow=.2)
    _glass()


def _standing(x, y, z, pitch):
    """Upright, a corner towards us, seen from a little above."""
    return at(0, 0, 0, 1, (0, 0, 44), at(x, y, z, 1, (pitch, 0, 0)))


def _tower(root, w, h, brick, roof='#6a6a5c', rows=4, line=.6):
    box(-w, w, -h, h, -w, brick, 2*w, .3, line, root)
    top = at(0, 0, h, 1, (-90, 0, 0), root)
    box(-w*.86, w*.86, -w*.86, w*.86, -.4, roof, .6, .1, .2, top)
    for side in (0, -90):
        face = at(0, 0, 0, 1, (0, 0, side), root)
        for q in (-.5, 0, .5):
            for r in range(rows):
                z = -h+(r+.7)*2*h/(rows+.3)
                box(q*w*1.1-.16*w, q*w*1.1+.16*w, z-.5*h/rows, z+.5*h/rows, -w-.3, '#5a2c1c', .3, 0, 0, face)


def _lens_block(on):
    _sand()
    round_plate(-2.6, 3.4, 8.6, 12, '#fdf0d2', 1, .2, glow=.35)
    _tower(_standing(-2.6, 4, 2.8, 24), 3.5, 3.8, ('#a87c58', '#e8301c')[on], ('#c8b090', '#f49070')[on], 3, .3)
    _glass()


def _hatted():
    """A broad hat and two shoulders, no face to speak of."""
    coat = ink('#6a5234', .8, glow=.08)
    shape([(-15, -18), (-15, -12.6), (-9, -8.0), (-3.4, -3.4), (3.4, -3.4), (9, -8.0), (15, -12.6), (15, -18)], 1, coat, 3, .6, .4)
    shape([(-3.4, -4), (0, -14), (3.4, -4)], .2, '#c0a070', .6, .1)
    blob((0, 0, -2.6), (4.2, 3.4, 3.8), '#8a5c3c', line=.3)
    felt = ink('#a88a3c', .8, glow=.12)
    loft([(-.4, 0, 0, 9.8, 4.6), (.6, 0, 0, 10.0, 4.8), (1.4, 0, 0, 5.0, 4.0), (5.0, 0, 0, 4.4, 3.4), (6.0, 0, 0, 3.0, 2.4)], felt, None, line=wide(.5))
    box(-4.7, 4.7, 1.4, 2.8, -4.4, '#4a3820', .4, .1)


def _corner(sx, sz, inward, fill, edge, reach=13.6):
    """An arrow lying in one corner of the key, with a coloured edge."""
    angle = {(-1, 1): -45, (1, 1): 225, (-1, -1): 45, (1, -1): 135}[sx, sz]
    tip = reach-9.4 if inward else reach
    root = at(sx*tip, -9, sz*tip, 1., (0, -(angle if inward else angle+180), 0))
    outline = [(1.6, 0), (-5.0, 6.6), (-7.4, 6.6), (-7.4, 3.0), (-13.4, 3.0), (-13.4, -3.0), (-7.4, -3.0), (-7.4, -6.6), (-5.0, -6.6)]
    plate([(x*.94, z*.94) for x, z in outline], 0, .6, ink(edge, .5, glow=.2), root, .1, segments=1, line=0)
    plate([(-1.4, 0), (-5.6, 4.2), (-5.6, 1.5), (-11.6, 1.5), (-11.6, -1.5), (-5.6, -1.5), (-5.6, -4.2)], -1, .6, ink(fill, .5, glow=.3), root, .1, segments=1,
          line=0)


def _gather(corners, inward, fill, edge):
    """Keep these people in sight, or let them go: arrows close on a man or leave him."""
    _sand()
    halo(0, 8, 13, '#fff2cc', 15.6, .8)
    _hatted()
    for corner in corners:
        _corner(*corner, inward, fill, edge)


TOP, ALL = ((-1, 1), (1, 1)), ((-1, 1), (1, 1), (-1, -1), (1, -1))
round_up = partial(_gather, TOP, True, '#fffaf0', '#d8281c')
round_up_on = partial(_gather, TOP, False, '#ffffff', '#c8281c')
let_go = partial(_gather, TOP, False, '#fffaf0', '#d82850')
let_go_on = partial(_gather, ALL, True, '#f0301e', '#8a1410')


def swap(on=False):
    """The view turns over: the near corners and the far ones change places."""
    _sand()
    shape([(0, 8.6), (8.6, 0), (0, -8.6), (-8.6, 0)], 0, '#2a98a0', 1, .3, .4, glow=.2)
    shape([(0, 7.8), (7.2, .4), (-7.2, .4)], -1.2, '#58b8b8', .3, 0, 0, glow=.2)
    red, grey = ('#e02a1c', '#4a0f10'), ('#b8a88c' if not on else '#d8d0bc', '#3a1a1c')
    for sx, sz in ALL:
        _corner(sx, sz, True, *(red if (sz > 0) == on else grey), reach=14.2)


def turnover(back=False):
    """A slab of the city turned in the hand; the red side is the one that comes."""
    _sand()
    red, bone = '#e0261a', '#e6dcc4'
    edge, side, over, under = (red, '#b0a48c', red, bone) if not back else ('#e6dcc4', red, bone, red)
    shape([(-14, 1.4), (0, -5.6), (14, 1.4), (14, -2.8), (0, -9.8), (-14, -2.8)], 1, side, 1, .2, .6, glow=.15)
    shape([(0, 8.6), (14, 1.6), (0, -5.4), (-14, 1.6)], 0, edge, 1, .2, .6, glow=.2)
    shape([(0, 6.4), (9.8, 1.6), (0, -3.2), (-9.8, 1.6)], -1.2, '#4a86b4', .4, 0, .2, glow=.2)
    shape([(-9.4, 1.6), (9.4, 1.6), (0, -3.0)], -1.7, '#7cc4d0', .2, 0, 0, glow=.2)
    for s, tone in ((1, over), (-1, under)):
        mat, z0 = ink(tone, .5, glow=.18), 8.8 if s > 0 else -9.4
        cord(curve([(s*9.4, -2, z0-s*1.4), (s*6.4, -2, z0+s*2.8), (0, -2, z0+s*4.0), (-s*4.4, -2, z0+s*3.2)], 8), 1.5, mat, None, line=wide(.45))
        head = at(-s*5.0, -2.4, z0+s*2.8, 1, (0, 24, 0))
        plate([(-s*5.4, 0), (s*1.4, 3.8), (s*1.4, -3.8)], -1, 2, mat, head, .2, segments=1, line=wide(.45))


def hollow():
    """Take the buildings off the street: one stands here."""
    _sand()
    _tower(_standing(0, 0, -1.0, 28), 7.4, 8.8, '#c07850', '#6c7060', 4, .45)


def hollow_on():
    """And here is only its plot."""
    _sand()
    halo(0, 4, 13, '#8a7c50', 15.6, .7)
    shape([(0, 1.4), (12.4, -4.4), (0, -10.6), (-12.4, -4.4)], 0, '#fbeccc', .8, .1, .7, glow=.3)


# --- a person's popup ------------------------------------------------------

def focus():
    """Bring him to the middle."""
    wall('#f4dcc0', glow=.2)
    person((0, 0, 1.0), 4.6, '#6a7a34', shirt='#f0e2c0', tie='#8a3a1c', hat=('#c8963a', '#6a3a1c'), eyes=not o.small, turn=(5, 0, 0), line=.5)
    red = ink(RED, .4, glow=.16)
    for sx in (-1, 1):
        for sz in (-1, 1):
            box(min(sx*14.6, sx*6.6), max(sx*14.6, sx*6.6), min(sz*14.6, sz*11.6), max(sz*14.6, sz*11.6), -9, red, 1.6, .3, .5)
            box(min(sx*14.6, sx*11.6), max(sx*14.6, sx*11.6), min(sz*14.6, sz*6.6), max(sz*14.6, sz*6.6), -9.4, red, 1.6, .3, .5)


def switch_view():
    streets(6.4, 1.6, 1.6, block='#e8b494', road='#fff0d4')
    _tower(_standing(0, -4, -.6, 26), 5.6, 7.4, '#d0683c', '#7a7a68', 4)


def revoke():
    """The order is crossed out."""
    _sand()
    red = ink(RED, .4, glow=.14)
    loft([(-3.0, 0, 0, 1.5, 1.4), (3.4, 0, 0, 2.6, 2.3), (9.6, 0, 0, 3.2, 2.8), (11.6, 0, 0, 2.3, 2.0)], red, None, line=wide(.8))
    ball((0, 0, -8.2), (2.7, 2.3, 2.7), red, None, line=wide(.8))
    for a in (42, -42):
        box(-15, 15, -1.35, 1.35, -7-a/60, '#3a3a24', 1.2, .3, .3, at(0, 0, 0, 1, (0, a, 0)))


def hold():
    """Wait here."""
    _sand()
    hand((0, -2, -2.4), 5.2, (0, -90, 0), curl=(.04,)*4, thumb=(52, .1), raised=True, cuff='#fbf6ea', sleeve='#4a4a52', line=.55)
    _arrow(14.2, -1.0, 0, .78, y=-3)
    _arrow(-14.2, -1.0, 180, .78, y=-3)


def alight():
    """Out of the car: a dark figure and the way he goes."""
    _sand()
    dark = '#3a2c26'
    root = person((6.0, 0, 8.6), 2.5, dark, shirt='#8a6a54', tie=dark, hat=(dark, '#1c1412'), eyes=False, turn=(4, 0, -34), skin='#a87854', line=.5)
    for s in (-1, 1):
        trouser(root, [(s*.75, -.4, -4.0), (s*1.25, -.6, -8.0)], '#4a3a30', 1.15, .85)
        ball((6.0+s*3.2-1, -3, -12.6), (2.6, 2.4, 1.4), ink('#1a1412', .3), None, line=wide(.4))
    arm(root, [(-2.2, 0, -2.6), (-2.9, -.4, -4.6), (-2.2, -1.2, -6.2)], dark, r=.8, tip=.6, fist=.5)
    _arrow(-13.8, 1.2, 180, 1.05)


# --- street orders ---------------------------------------------------------

def fire():
    """Kill: he opens up with a tommy gun."""
    wall('#5a5a34')
    halo(9, 8, 14, '#f0a83c', 15.9, .9)
    person((-3.8, 1, 4.8), 3.9, '#8a5a2c', shirt='#fbf6ea', tie='#c8281a', hat=('#5a3a1c', '#1c1410'), eyes=False, turn=(4, 0, 36), line=.5)
    tommy((1.6, -8, -2.4), 1.5, (0, -24, 0), line=.5)
    arm(None, [(-9.0, -3, -2.4), (-8.4, -7, -8.4), (-1.4, -9, -5.0)], '#8a5a2c', r=2.3, tip=1.8, fist=1.8)
    spike(11.4, 8.4, 9, 5.4, 2.2, -9, '#f8b02c', .3, .4)
    spike(11.4, 8.4, 9, 3.0, 1.4, -10, '#fff6c0', .1)


def brawl():
    """Assault: a fist in the face."""
    wall('#7a6a4c')
    halo(6, 6, 14, '#d8bc84', 15.9, .8)
    person((6.6, 2, 4.8), 4.4, '#e8e0cc', shirt='#fbf6ea', tie='#2f4a7a', locks='#6a4424', eyes=not o.small, turn=(8, 0, -52), line=.5)
    red = '#8a1c1a'
    arm(None, [(-19, -2, -9), (-12, -5, -4.4), (-3.4, -8, 1.8)], red, r=5.0, tip=3.6, cuff='#fbf6ea', fist=4.4, line=.6)
    lit = ink('#e8b080', .6, glow=.2)
    for i in range(4):
        stroke([(-3.0, -12.0, 5.0-i*2.1), (.2, -11.6, 4.8-i*2.1)], 1.25, lit, line=.4)
    spike(1.8, 6.0, 8, 5.4, 2.4, -5, '#fff2b0', .2, .4)


def tail():
    """One man round the corner, watching another go."""
    wall('#c88a4c')
    halo(-3, 8, 13, '#ffdc94', 15.9, .9)
    box(-20, -9.0, -20, 20, 2, '#3a2a1c', 4, .3, .5)
    person((-3.0, 8, 4.6), 2.3, '#8a5a34', shirt='#8a5a34', tie='#8a5a34', hat=('#6a4424', '#3a2414'), eyes=False, turn=(4, 0, 180), line=.4)
    person((7.8, -4, 3.0), 5.4, '#2a1c1a', shirt='#4a3028', tie='#2a1c1a', hat=('#2f201c', '#120c0a'), eyes=False, turn=(4, 0, -70), line=.5, skin='#8a5c40')


def stroll():
    """Go to: a long coat and two striding shoes."""
    wall('#5a5044')
    halo(0, -8, 18, '#b0a488', 15.9, .8)
    look(8)
    coat = ink('#c88f54', .8, glow=.12)
    loft([(18, 0, 0, 7.4, 4.4), (6, 0, 0, 7.0, 4.2), (-2.6, .4, 0, 8.6, 5.0)], coat, None, line=wide(.6))
    stroke([(0, -5, 18), (.4, -5.4, -2.4)], .5*o.unit**.5, '#6a4422')
    for x, z, lift in ((-4.2, -12.4, 0), (5.4, -10.4, 1)):
        trouser(None, [(x*.6, 0, -1), (x, -1, -10.4+lift)], '#3a4a30', 2.7, 2.2, line=.5)
        ball((x-1.4, -3, z), (4.2, 3.2, 2.0), ink('#2a1c14', .3), None, line=wide(.5))
    arm(None, [(-7.4, 0, 14), (-9.6, -1, 6), (-9.4, -2, -.6)], '#b87c44', r=2.2, tip=1.8, fist=1.7)


def bolt():
    """Flee: he runs for it."""
    wall('#e0c81c', glow=.12)
    halo(-6, 6, 17, '#fff07c', 15.9, .8)
    for z in (-3, -7.4, 6):
        stroke([(8.4, 8, z), (15.6, 8, z)], .7, '#a88c14')
    coat, cloth = '#7a4c30', '#a01c18'
    cord([(.6, 0, 6.6), (3.4, 0, -2.4)], lambda t: 3.6-.4*t, ink(coat, .8, glow=.12), None, line=wide(.6))
    blob((-2.0, 0, 11.6), (2.7, 2.5, 3.0), '#e0a878', line=.55)
    loft([(1.4, 0, 0, 3.4, 3.4), (2.0, 0, 0, 3.2, 3.2), (4.0, 0, 0, 2.6, 2.6)], ink('#5a3820', .8), at(-1.9, 0, 11.8, 1, (0, -10, 0)), line=wide(.45))
    trouser(None, [(2.6, 0, -2.4), (-5.4, -2, -4.4), (-5.0, -2, -11.4)], cloth, 2.3, 1.7, line=.6)
    trouser(None, [(3.6, 2, -2.4), (6.6, 2, -8.4), (13.4, 2, -8.0)], '#7a1412', 2.3, 1.7, line=.6)
    shoe((-6.4, -2, -12.4), 1.9, (0, 0, 180), '#241a14')
    shoe((13.4, 2, -8.4), 1.9, (0, 60, 180), '#241a14')
    arm(None, [(-1.4, -3, 7.0), (-6.8, -4, 3.4), (-10.4, -4, 7.4)], coat, r=1.6, tip=1.3, fist=1.4, cuff=None)
    arm(None, [(2.6, 3, 6.6), (8.0, 3, 5.4), (9.6, 3, .4)], coat, r=1.6, tip=1.3, fist=1.4, cuff=None)


def nix():
    """Never mind."""
    wall('#c48a64')
    halo(8, -8, 17, '#e8b48c', 15.9, .8)
    for a, y in ((44, -3), (-44, -5)):
        slab = at(0, y, 0, 1, (0, a, 0))
        plate([(-14.8, -2.7), (14.8, -2.7), (14.8, 2.7), (-14.8, 2.7)], 0, 2, ink('#fbd62a', .4, glow=.2), slab, .7, line=wide(.9))


# --- the message log -------------------------------------------------------

def automatic(where=(0, 0, 0), scale=1., turn=(0, -28, 0), steel=('b4bec8', 'c6cfd8')):
    """The boss's own army pistol: muzzle at the upper right."""
    root = at(*where, scale, turn)
    gun = pistol.build(root, steel)
    gun.location, gun.scale, gun.rotation_euler.z = (-.4, 0, -2.6), (.116,)*3, pi
    k.outline(pistol.contour(gun, -1), wide(.55))
    return root


def sidearm():
    _sand()
    automatic((.6, -1, .4), 1.12, steel=('5a6066', '767d84'))
    for x, z in ((-12, 14), (10, -4)):
        lamp((x, -26, z), 5200, '#fff4e0', 5)


def crooks():
    """Gangsters and police: a dark pistol laid across a policeman's badge."""
    _sand()
    gold = k.foil(*BRASS)
    shape([(-9.4, 10.4), (-4.4, 11.4), (0, 14.4), (4.4, 11.4), (9.4, 10.4), (12.0, 3.0), (9.4, -6.4), (0, -14.0), (-9.4, -6.4), (-12.0, 3.0)], 3, gold, 2, .8, .8)
    cord([(7.0*cos(2*pi*i/36), 2.4, .6+7.0*sin(2*pi*i/36)) for i in range(36)], .8, ink('#8a4a12', .4), None, closed=True, line=0)
    black = ink('#16161c', .35)
    gun = at(-.4, -4, 1.0, 1, (0, -42, 0))
    box(-10.6, 13.4, 1.0, 6.4, -1, black, 3, .8, .5, gun)
    plate([(-10.4, 2.0), (-3.4, 2.0), (-5.0, -8.6), (-12.4, -7.4)], -1, 3, black, gun, .8, line=wide(.5))
    box(-9.0, 12.4, 5.2, 5.9, -1.5, '#7a8088', .4, .1, 0, gun, glow=.2)


def exclaim():
    _sand()
    black = ink('#121216', .3)
    loft([(-3.4, 0, 0, 1.6, 1.5), (3.4, 0, 0, 2.9, 2.6), (10.4, 0, 0, 3.7, 3.3), (12.6, 0, 0, 2.6, 2.3)], black, None, line=wide(.4))
    ball((0, 0, -9.0), (3.1, 2.7, 3.1), black, None, line=wide(.4))


def tally():
    """Waiting: a held-up hand, and the days scratched on the wall."""
    _sand()
    scratch = '#8a6418' if ground == 'stone' else '#d8a83c'
    for x in (5.4, 8.6, 11.8):
        stroke([(x, 10, -9), (x, 10, 9)], .85, scratch)
    for z in (6.4, 11.4):
        stroke([(-13.4, 10, z), (13.4, 10, z+.6)], .7, scratch)
    hand((-3.4, -2, -4.4), 5.6, (0, -90, 0), skin=PALE, curl=(.04,)*4, thumb=(34, .5), spread=2, cuff=None, line=.6)


def envelope():
    """Messages may come through."""
    wall('#8a6a3c')
    halo(-6, 8, 16, '#c8a868', 15.9, .8)
    root = at(0, 0, 0, 1, (0, -6, 0))
    box(-13.4, 13.4, -8.4, 8.4, 0, '#fbf6ea', 1.2, .3, .9, root, glow=.25)
    for a, b in (((-13.0, 8.0), (0, -1.4)), ((13.0, 8.0), (0, -1.4))):
        stroke([(a[0], -.7, a[1]), (b[0], -.8, b[1])], .5, '#a89c84', root)
    box(7.4, 12.0, 3.0, 7.4, -.8, '#d8381e', .4, .1, .4, root)
    round_plate(0, -1.0, 2.7, -1.4, '#b8201a', .8, .4, .5, root)


def filter_(colour):
    """This gang's shots only."""
    _sand()
    round_plate(0, 0, 14.4, 6, '#fffaf0', 1, .3, .4, glow=.3)
    round_plate(0, 0, 12.8, 5, GANG[colour], 1, .2, glow=.35)
    halo(-6, 7, 9, '#ffffff', 4.8, .35)
    dark = ink('#17171c', .3)
    steel = ink('#c8d0d8', .3, glow=.2)
    box(-3.0, 14.2, .8, 3.8, -2, dark, 2, .4, .5)
    box(-1.4, 13.4, 2.4, 3.4, -2.6, steel, .4, .1)
    box(-5.4, 1.0, -1.6, 4.4, -2.4, dark, 2.6, .8, .5)
    box(-4.2, -.2, .8, 2.4, -3.2, steel, .4, .2)
    plate([(-4.4, 3.8), (-7.0, 5.4), (-9.0, 2.0), (-13.4, -6.0), (-8.8, -7.4), (-5.0, -1.4)], -2, 2.4, ink('#4a2a18', .4), None, .5, line=wide(.5))
    cord(curve([(-4.4, -2, -1.4), (-3.4, -2, -4.0), (-.4, -2, -3.8), (.2, -2, -1.2)], 6), .55, dark, None, line=0)


def lawman():
    """The city's police: a plain gold shield on the stone."""
    _sand()
    city.shield()


def agency():
    """The federal men: a bald eagle behind a striped shield, our own mark."""
    _sand()
    wing = [(0, 5.4), (3.4, 6.4), (7.4, 10.0), (14.4, 12.6), (14.0, 8.6), (12.8, 8.0), (13.0, 4.6), (10.8, 4.2), (10.4, 1.0), (7.6, 1.2), (5.0, -4.0), (0, -7.0)]
    shape([*wing, *((-x, z) for x, z in wing[-2:0:-1])], 1, '#2e241c', 1.4, .3, .3)
    shape([(-2.6, -5), (2.6, -5), (5.4, -13.4), (0, -14.6), (-5.4, -13.4)], 2, '#fffaf0', 1, .2, .4, glow=.25)
    blob((0, -1, 9.0), (3.4, 2.6, 3.6), '#fffaf0', line=.4, glow=.25)
    shape([(-2.4, 9.8), (-6.0, 8.0), (-2.4, 7.4)], -3.6, '#f0b020', .6, .1, .3, glow=.2)
    shield = [(-4.6, 4.6), (4.6, 4.6), (4.6, -2.0), (0, -7.6), (-4.6, -2.0)]
    shape(shield, -2, '#fffaf0', .8, .1, .5, glow=.3)
    for x, foot in ((-3.0, -3.4), (0, -6.8), (3.0, -3.4)):
        box(x-.75, x+.75, foot, 2.0, -2.8, '#d0281c', .4, 0, glow=.2)
    box(-4.4, 4.4, 1.6, 4.4, -3.0, '#24489c', .4, 0, glow=.2)


def iris():
    """Look at it."""
    _sand()
    shape([(-13.6, 0), (-8.4, 5.4), (0, 8.0), (8.4, 5.4), (13.6, 0), (8.4, -5.0), (0, -7.0), (-8.4, -5.0)], 0, '#fffaf0', 1, .3, .8, glow=.3)
    round_plate(0, .4, 5.9, -.6, '#7a5a20', .8, .3, .4)
    round_plate(0, .4, 3.0, -1.4, '#141418', .6, .2)
    blob((-2.2, -2.6, 2.8), 1.25, '#ffffff', glow=.8)
    cord(curve([(-14, -1.4, .4), (-8.4, -1.4, 6.4), (0, -1.4, 9.2), (8.4, -1.4, 6.4), (14, -1.4, .4)], 8), 1.0, ink('#8a5a20', .6), None, line=wide(.3))


def wastebasket():
    _sand()
    look(20)
    tin = k.foil(*STEEL)
    loft([(-11.4, 1.4, 0, 6.0, 6.0), (3.4, 1.4, 0, 8.4, 8.4), (4.6, 1.4, 0, 9.4, 9.4), (4.6, 1.4, 0, 8.0, 8.0), (1, 1.4, 0, 7.4, 7.4)], tin, None, line=wide(.8))
    for x in (-3.6, 1.4, 6.4):
        stroke([(x*.72+.4, -8.8, -10), (x+.1, -9.6, 2.4)], .5, '#4a545c')
    for x, z, r in ((-7.4, 11.4, 4.2), (.6, 6.6, 4.0)):
        blob((x, -1, z), (r, r*.9, r*.86), '#fffaf0', line=.6, glow=.3)
        stroke([(x-1.8, -4.8, z+.6), (x, -5.0, z-.8), (x+1.8, -4.8, z+.8)], .35, '#a89c88')


def _step(way, end):
    """Arrows through the log, over a speech balloon."""
    _sand()
    shape([(-13, 2.4), (-9.4, 9.4), (0, 11.8), (9.4, 9.4), (13, 2.4), (9.4, -5.0), (3.4, -7.0), (8.4, -13), (-3.4, -7.4), (-9.4, -5.0)], 8, '#fffaf0', 1, .3, .6, glow=.3)
    angle = 0 if way > 0 else 180
    if end:
        for tip in (12.4, 2.6):
            root = at(way*tip, -6, 2.0, 1, (0, -angle, 0))
            plate([(0, 0), (-8.8, 7.0), (-8.8, -7.0)], -1, 2, ink(RED, .4, glow=.14), root, .6, segments=1, line=wide(.7))
    else:
        _arrow(way*8.4, 2.0, angle, 1.2, line=.7)


# --- tagged people and the prompts -----------------------------------------

def hats():
    """The people on the list."""
    wall('#7a7a54')
    halo(0, 6, 18, '#c8c490', 15.9, .9)
    for x, coat, felt in ((-9.6, '#5a4430', '#7a5a34'), (9.6, '#4a4e58', '#6a7078'), (0, '#8a5a2c', '#b0803c')):
        person((x, 4 if x else -2, 1.2), 3.1, coat, shirt='#fbf6ea', tie='#c8281a', hat=(felt, '#2a1c14'), eyes=False, turn=(4, 0, -x*2), line=.45)


def _page(x=0., tilt=-10, w=6.4, h=9.4, ruled=5):
    root = at(x, 0, 0, 1, (0, tilt, 0))
    box(-w, w, -h, h, 0, '#fdf6e2', .8, .2, .7, root, glow=.25)
    step = 2*h/(ruled+1.4)
    for i in range(ruled):
        z = h-step*(i+1.1)
        box(-w*.74, w*(.74 if i % 2 else .5), z-.16*step, z+.16*step, -.6, '#6a6458', .3, 0, 0, root)
    return root


def papers():
    """The orders on the list."""
    wall('#7a7a54')
    halo(0, 4, 18, '#c8c490', 15.9, .9)
    _page(-7.6, -14, 5.0, 5.6, 4)
    _page(1.4, 8, 5.0, 5.6, 4)
    _arrow(7.0, 0, 180, .72, y=-6, line=.5)


def letter():
    _sand()
    _page(0, -10)


def letter_out():
    """Strike it out."""
    _sand()
    root = _page(-1.4, -10)
    box(-7.4, 7.4, -.65, .65, -1.4, RED, .5, .1, 0, root, glow=.2)
    _arrow(5.4, 1.0, 180, .85, y=-6)


def thumb(way):
    """A fist with the thumb up or down, blue sleeve at the right, on the worn face of a coin."""
    wall('#a89b84')
    halo(-6, 8, 20, '#d8ccb2', 15.9, .9)
    halo(10, -10, 15, '#6e6350', 15.8, .6)
    root = at(-1.0, 0, 0, 1.12)
    tan, lit = ink('#b87848', .6, glow=.18), ink('#d09160', .6, glow=.2)
    if way < 0:
        tan = lit
    low = -way*2.4
    palm = [ball((-1.0, 0, low), (5.8, 4, 5.6), tan, line=0), cord([(0, 0, low), (6, 0, low)], 4.6, tan, line=0)]
    if way < 0:
        # Seen from behind, the knuckles form a single scalloped edge.
        for i, x in enumerate((-5.3, -6.2, -5.8, -4.8)):
            palm.append(ball((x, -.6, low+(i-1.5)*2.65), (2.35, 3.25, 1.9), tan, line=0))
    fuse(palm, .3, tan, root, line=wide(.6), soften=8)
    if way > 0:
        for i in range(4):
            z = low+(1.5-i)*2.7
            tip = (-6.1, -6.5, -6.0, -5.0)[i]
            stroke([(-.4-i*.25, -4.4, z-.3), (tip, -4.6, z+.2), (tip-.6, -2.6, z+.4)],
                   1.55-.22*(i == 3), lit, root, line=.45, soft=5)
    # The thumb widens from the wrist into its ball, narrows at the middle joint and ends in a flat, slightly
    # bent-back pad. Never a round end wider than the joint below it: at 24 pixels that prints as a bulb.
    joints = curve([(4.4, -1.6, way*-1.2), (2.0, -2.4, way*2.3), (-.2, -2.8, way*5.4),
                    (-1.1, -2.8, way*8.0), (-1.3, -2.8, way*10.3)], 8)
    if way < 0:
        joints = [(x, -y, z) for x, y, z in joints]
    widths = (3.6, 3.5, 2.8, 2.35, 2.3, 2.15, 1.65)

    def girth(t):
        i = min(int(t*6), 5)
        return widths[i]+(widths[i+1]-widths[i])*(t*6-i)
    fuse([cord(joints, girth, lit, line=0), ball(joints[-1], (1.6, 1.6, 1.15), lit, line=0)], .22, lit, root, line=wide(.55), soften=5)
    if way > 0 and not o.small:
        nail = at(-1.1, -4.9, way*9.4, 1, (0, way*-8, 0), root)
        blob((0, 0, 0), (.9, .35, 1.35), '#eec39a', nail, glow=.25)
    loft([(5.8, low, 0, 5.4, 5.4), (8.4, low, 0, 5.6, 5.6)], ink('#fffaf0', .7, glow=.25), root, axis='x', line=wide(.5))
    loft([(8.4, low, 0, 6.0, 6.0), (22, low, 0, 7.2, 7.2)], ink('#3a78c0', .7, glow=.15), root, axis='x', line=wide(.5))


def again():
    wall('#b0a878')
    round_plate(0, 0, 13.4, 6, '#f6ea84', 1, .3, .6, glow=.2)
    red = ink('#c8241a', .4, glow=.14)
    path = [(8.0*cos(a), -1, 8.0*sin(a)) for a in (pi*(-.36+1.62*i/40) for i in range(41))]
    cord(path[4:], 1.9, red, None, line=wide(.7))
    x, _, z = path[4]
    tip = at(x, -1.4, z, 1, (0, 62, 0))
    plate([(6.0, 0), (-1.2, 5.0), (-1.2, -5.0)], -1.4, 2.6, red, tip, .5, segments=1, line=wide(.7))


def _wire(points, colour):
    cord(curve(points, 10), 1.7, ink(colour, .35, glow=.12), None, line=wide(.7))


def joined():
    """The line is through."""
    wall('#8a8a5c')
    halo(0, 0, 15, '#c8c490', 15.9, .8)
    _wire([(-17, 0, 13), (-9, 0, 12), (-5.4, 0, 6.4), (-2.4, 0, 2.6)], '#f6e06a')
    _wire([(17, 0, -13), (9, 0, -12), (5.4, 0, -6.4), (2.4, 0, -2.6)], '#d0241a')
    root = at(0, -1, 0, 1, (0, 46, 0))
    for a, b, tone in ((-4.6, .2, '#fffaf0'), (.4, 4.6, '#e8dcc0')):
        loft([(a, 0, 0, 2.6, 2.6), (b, 0, 0, 2.9, 2.9)], ink(tone, .4, glow=.15), root, axis='x', line=wide(.6))


def parted():
    wall('#8a8a5c')
    halo(0, 0, 15, '#c8c490', 15.9, .8)
    _wire([(-17, 0, 10), (-6, 0, 12), (1, 0, 9), (3.4, 0, 5.0)], '#f6e06a')
    _wire([(17, 0, -10), (6, 0, -12), (-2, 0, -9.4), (-4.0, 0, -4.4)], '#d0241a')
    blob((3.8, -1, 4.0), (2.7, 2.4, 2.4), '#fffaf0', line=.6)
    blob((-4.4, -1, -3.2), (2.7, 2.4, 2.4), '#fffaf0', line=.6)


# --- a building's popup ----------------------------------------------------

def cease():
    """A shop under the no-entry sign."""
    _sand()
    grey = '#8a9298'
    box(-7.0, 7.0, -6.4, 5.4, 4, '#e8dcc0', 2, .2, .6, glow=.1)
    box(-8.0, 8.0, 3.4, 7.4, 2, grey, 2, .3, .5)
    box(-2.0, 2.0, -6.4, 1.4, 3, '#5a4a3a', 1, .1, .3)
    red = ink(RED, .4, glow=.16)
    cord([(11.4*cos(2*pi*i/44), -6, 11.4*sin(2*pi*i/44)) for i in range(44)], 1.75, red, None, closed=True, line=wide(.6))
    cord([(-8, -6, 8), (8, -6, -8)], 1.75, red, None, line=wide(.6))


def takings():
    """Open for business: money comes in again."""
    _sand()
    o.note((0, 0, 0), 5.0, (0, 34, 0), tone='#a9bc98', line=.7)


def repair():
    _sand()
    root = at(.6, 0, .4, 1, (0, 34, 0))
    loft([(-13.4, 0, 0, 1.7, 1.6), (6, 0, 0, 1.45, 1.4)], ink('#9a6434', .5), root, line=wide(.8))
    steel = k.foil(*STEEL)
    box(-3.0, 6.8, 5.0, 10.4, -2.4, steel, 4.8, .7, .9, root)
    plate([(-3.0, 9.8), (-3.0, 6.4), (-9.4, 4.4), (-10.0, 6.0)], -1.2, 2.4, steel, root, .3, line=wide(.8))


def boarded():
    """Boarded up for good."""
    wall('#a08a5c')
    box(-11, 11, -13.4, 13.4, 6, '#8a3a24', 2, .4, .7)
    box(-8.4, 8.4, -11, 11, 4.6, '#15171c', 1, .2, .4)
    for z, a in ((6.0, 12), (-.4, -10), (-6.8, 9)):
        root = at(0, -1, z, 1, (0, a, 0))
        box(-12.6, 12.6, -1.75, 1.75, 0, '#d8a45c', 1.4, .3, .7, root)
        for x in (-10.4, 10.4):
            blob((x, -.4, 0), .6, '#3a2a1c', root)


def sellout():
    _sand()
    dollar((0, 0), 12.7, ink('#157060', .35, glow=.12), line=1.0, bar=ink('#2f9c84', .35, glow=.12))


def every():
    _sand()
    dollar((0, 0), 12.7, line=1.0)


def owned():
    _sand()
    dollar((-4.8, 2.4), 10.7, line=.9, y=2)
    person((6.0, -4, -5.0), 3.3, '#1c1c22', shirt='#fbf6ea', tie='#1c1c22', hat=('#1c1c22', '#5a5a62'), eyes=False, turn=(4, 0, -8), line=.5)


def racket():
    """Paying for protection."""
    _sand()
    dollar((2.8, 2.6), 10.7, line=.9, y=2)
    revolver((1.0, -5, -4.4), 1.8, (0, 0, 0), line=.8)


def kick():
    """Sacked."""
    wall('#d8d4a4', glow=.1)
    halo(-7, 7, 15, '#fbf6d4', 15.9, .9)
    trouser(None, [(-18, 0, 13), (-9.4, 0, 6.4), (-4.4, 0, -1.4)], '#4a5a2c', 5.4, 4.2, line=.7)
    loft([(-5.4, -1.0, 0, 4.4, 4.4), (-2.6, -2.6, 0, 4.2, 4.2)], ink('#b8241c', .6), at(0, 0, 0, 1, (0, 32, 0)), axis='x', line=wide(.5))
    boot = ink('#6a2a18', .3)
    fuse([ball((-1.0, 0, -4.4), (4.4, 3.6, 4.0), boot, line=0), cord([(0, 0, -4.4), (6.4, 0, -.6), (11.4, 0, 3.4)], lambda t: 3.4-.7*t, boot, line=0)], .3, boot, None,
         line=wide(.7), soften=8)
    cord([(-1.6, -.4, -8.8), (5.4, -.4, -4.8), (13.4, -.4, 1.2)], 1.0, ink('#1c1412', .5), None, line=wide(.4))
    spike(12.6, 8.4, 8, 3.4, 1.4, -4, '#e8a01c', .2, .3)


def homeward():
    """Back to base."""
    wall('#eee6c8', glow=.12)
    box(-30, 30, -30, -4.4, 12, '#a8683c', 1, 0)
    box(-9.4, 6.4, -5.4, 6.4, 4, '#c8642c', 3, .2, .7)
    plate([(-11.4, 6.0), (8.4, 6.0), (3.4, 12.4), (-6.4, 12.4)], 2, 4, ink('#8a3418', .7), None, .3, line=wide(.7))
    for x in (-6.4, -1.4, 3.6):
        box(x-1.2, x+1.2, .4, 4.0, 3.4, '#ffe08c', .5, .1, .3, glow=.3)
    box(-2.9, .1, -5.4, -.8, 3.4, '#3a1c10', .5, .1)
    _arrow(-1.0, -3.4, 135, 1.35)


def wage():
    wall('#f4e6cc', glow=.15)
    halo(-6, 8, 16, '#fff8e4', 15.9, .8)
    dollar((0, 0), 12.7, line=1.1)


def arcade():
    """The way in when nobody has painted the place: a stone arcade with a bill on the wall."""
    dim(.9, .8, .9)
    wall('#2a2c22')
    halo(-1.0, -2, 9, '#8a9a5c', 15.9, .9)
    stone, dark = ink('#a8a694', .85), ink('#6e6c5c', .85)
    for i, x in enumerate((-1.4, 1.6, 4.0)):
        box(x-.7, x+.7, -11, 6, 12-i*1.6, '#c8ccb4', 1, .2, .2, glow=.15)
    box(-30, 30, -30, -10.6, -4, '#77745f', 30, .2, .3)
    # the arches: three stout piers and the band above them
    for x in (-13.6, 5.4):
        box(x-2.0, x+2.0, -12, 7, 0, stone, 8, .4, .4)
        box(x-2.6, x+2.6, 5.6, 7.6, -.8, '#d8d6c4', 9, .3, .35)
        box(x-2.6, x+2.6, -12.4, -10.4, -.8, '#d8d6c4', 9, .3, .35)
    n = 14
    for c, r in ((-4.1, 7.6),):
        for s in (-1, 1):  # one spandrel each side, so that neither outline is hollow
            curve_ = [(c+s*r*cos(pi/2*i/n), 5.4+r*.62*sin(pi/2*i/n)) for i in range(n+1)]
            shape([*curve_, (c, 13), (c+s*r, 13)], -.4, stone, 7, .1, .3)
    box(-30, 30, 10.4, 30, -1.4, '#8a887a', 9, .3, .4)
    box(-30, 30, 11.6, 12.4, -2.0, '#4a4a40', .4, 0)
    for i in range(-6, 8):
        box(i*2.1-.55, i*2.1+.55, 13.0, 14.2, -2.0, '#4a2a20', .4, .1)
    box(7.4, 30, -11, 10.4, -.6, dark, 7, .2, .4)
    bill = at(11.0, -1.4, .4, 1, (0, 5, 0))
    box(-3.0, 3.0, -3.8, 3.8, 0, '#f0ead4', .3, .05, .3, bill, glow=.2)
    box(-2.2, 2.2, 1.6, 2.6, -.3, '#8a2a1c', .2, 0, 0, bill)
    for z in (.4, -.8, -2.0):
        box(-2.2, 2.2, z-.22, z+.22, -.3, '#7a7464', .2, 0, 0, bill)


def barrel():
    """Drink: a bottle on its barrel."""
    look(8)
    wall('#f4ecd8', glow=.2)
    wood = ink('#a06a34', .6)
    loft([(-13.4, .6, 0, 7.4, 7.0), (-7.4, .6, 0, 8.8, 8.4), (-1.4, .6, 0, 7.6, 7.2)], wood, None, line=wide(.6))
    for z, r in ((-11.4, 8.0), (-4.0, 8.4)):
        cord([(.6+r*cos(2*pi*i/40), r*.95*sin(2*pi*i/40), z) for i in range(40)], .62, ink('#4a4a48', .4, .2), None, closed=True, line=wide(.2))
    glass = ink('#d8a238', .15, glow=.18)
    loft([(-1.0, .6, -1, 3.8, 3.6), (5.4, .6, -1, 3.8, 3.6), (8.0, .6, -1, 1.7, 1.6), (12.4, .6, -1, 1.5, 1.4)], glass, None, line=wide(.6))
    loft([(12.2, .6, -1, 1.9, 1.8), (13.8, .6, -1, 1.9, 1.8)], ink('#7a2418', .5), None, line=wide(.4))
    box(-2.0, 3.2, .8, 4.4, -4.8, '#fbf3dc', .4, .2, .3, glow=.2)
    loft([(-13.0, -8.4, -6, 2.6, 2.6), (-8.0, -8.4, -6, 2.9, 2.9)], ink('#fff8ea', .2, glow=.25), None, line=wide(.5))
    loft([(-12.4, -8.4, -6.2, 2.3, 2.3), (-9.6, -8.4, -6.2, 2.5, 2.5)], ink('#c87a24', .2, glow=.15), None, line=0)


def banknote():
    """Counterfeit: a folded bill."""
    look(24)
    wall('#f4ecd8', glow=.2)
    o.note((1.0, 2, 4.0), 5.0, (-30, 10, 0), tone='#7f9468', line=.8)
    o.note((-1.0, -6, -3.4), 5.0, (-30, 20, 0), tone='#a9be8e', line=.8)


def amphora():
    """An antique vase."""
    look(6)
    wall('#f4ecd8', glow=.2)
    clay = ink('#6a6a4c', .4)
    loft([(-13.4, 0, 0, 4.0, 4.0), (-11.8, 0, 0, 2.6, 2.6), (-4.4, 0, 0, 7.2, 7.0), (1.6, 0, 0, 8.6, 8.4), (5.4, 0, 0, 6.4, 6.2), (7.0, 0, 0, 3.0, 3.0), (11.6, 0, 0, 3.0, 3.0),
          (13.2, 0, 0, 5.0, 5.0)], clay, None, line=wide(.6))
    for s in (-1, 1):
        cord(curve([(s*3.0, 0, 11), (s*8.4, 0, 11.4), (s*10.0, 0, 7.0), (s*7.4, 0, 3.4)], 8), .95, clay, None, line=wide(.5))
    cord([(8.5*cos(2*pi*i/44), 8.2*sin(2*pi*i/44), .6) for i in range(44)], .75, ink('#c87a3a', .5, glow=.1), None, closed=True, line=0)
    cord([(5.4*cos(2*pi*i/44), 5.2*sin(2*pi*i/44), -7.2) for i in range(44)], .5, ink('#c87a3a', .5, glow=.1), None, closed=True, line=0)
    halo(-3.4, 2.4, 2.6, '#c8c8a8', -9.4, .7)


BUILDERS = {fn.__name__: fn for fn in (
    blank, halt, onward, query, swap, turnover, hollow, hollow_on, focus, switch_view, revoke, hold, alight, fire, brawl, tail, stroll,
    bolt, nix, sidearm, crooks, exclaim, tally, envelope, lawman, agency, iris, wastebasket, hats, papers, letter, letter_out, again, joined, parted, cease, takings, repair,
    boarded, sellout, every, owned, racket, kick, homeward, wage, arcade, barrel, banknote, amphora)}
BUILDERS.update({f'filter_{c}': partial(filter_, c) for c in GANG})
BUILDERS.update({'round_up': round_up, 'round_up_on': round_up_on, 'let_go': let_go, 'let_go_on': let_go_on, 'swap_on': partial(swap, True),
                 'turnover_back': partial(turnover, True)})
for _on in (False, True):
    BUILDERS.update({f'lens_{view}'+'_on'*_on: build for view, build in (
        ('plan', partial(_lens, 1.7, _on)), ('roof', partial(_lens, 2.9, _on)), ('block', partial(_lens_block, _on)))})
# The lists' pictures on the bright grounds, and the City Plan's tools on stone.
BUILDERS.update({'sidearm_lit': partial(on_ground, 'orange', sidearm), **{f'{fn.__name__}_lit': partial(on_ground, 'blue', fn) for fn in (crooks, exclaim, tally)}})
BUILDERS.update({f'bar_{name}': partial(city.on_stone, _sand, name) for name in ('bounds', 'bounds_on', 'bank', 'value', 'police', 'hall', 'gun', 'paper')})
BUILDERS.update({'thumb_up': partial(thumb, 1), 'thumb_down': partial(thumb, -1)})
BUILDERS.update({'log_first': partial(_step, -1, True), 'log_back': partial(_step, -1, False), 'log_next': partial(_step, 1, False), 'log_last': partial(_step, 1, True)})
