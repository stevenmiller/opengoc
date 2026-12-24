# SPDX-License-Identifier: GPL-3.0-or-later
"""Scenes for the clipboard's list filters and the small keys of the clipboard and the rolodex.

Most print 19 to 27 pixels wide: one head, or one object, on a plain bright ground.
"""
from math import cos, pi, sin

from mathutils import Vector

import key_models as k
import lieutenant as sitters
from lieutenant import Dress, Look
from key_models import cast, cord, curve, ink, loft, plate
import order_models as o
from order_models import (arm, at, blob, box, crop, dim, flame, halo, hand, lamp, look, person, shape, stroke, trouser, wall, wide)
from scenes_boxes import cap, dollar, round_plate, spike
from scenes_city import BRASS, revolver

SKIN, WHITE = o.SKIN, o.WHITE


# --- people ----------------------------------------------------------------

def bust(coat, z=3.6, scale=5.0, turn=0, **kw):
    kw.setdefault('tie', '#23262e')
    return person((0, 0, z), scale, coat, turn=(4, 0, turn), **kw)


def drapes(colour, dark, light):
    wall(dark)
    halo(0, 8, 18, light, 15.9, .8)
    for x in (-15, -10.6, -6.2, 6.2, 10.6, 15):
        loft([(-30, x, 12, 2.4, 1.6), (30, x, 12, 2.4, 1.6)], ink(colour, .8), None, line=0)


def mayor():
    drapes('#8c1418', '#4e0c10', '#a82424')
    sitters.light()
    look = Look(flesh='#e4aa82', lid='#bf8262', locks='#b9b0a4', brows='#6f6257', hair='fringe', gaze=.6, jaw=1.05, smile=.8, eyes=1.28, brow=2.8)
    _, root, _, cloth = sitters.figure((0, 0, -4.0), 1.4, look, Dress('#33312e', '#45423d', silk='#f4efe2', chalk=''), turn=0, face=-8)
    # He folds his hands on the desk.
    linen = ink('#fbf6ea', .8, glow=.15)
    for s in (-1, 1):
        path = [(s*5.0, 1.0, -3.2), (s*6.9, .9, -3.1), (s*8.1, -.4, -5.0), (s*7.9, -3.0, -6.8), (s*5.4, -6.0, -7.4), (s*2.9, -7.4, -6.5)]
        sitters.sleeve(path, sitters.girth, cloth, root, s*1.1)
        sitters.cuff(path, linen, root)
        hand((s*1.1, -8.4-.4*s, -5.7), 1.25, (180, 90+s*66, 0), skin=look.palm, curl=(.55, .6, .65, .7), thumb=(34, .4), spread=4, cuff=None, flip=s, line=.4, parent=root)


def chief():
    wall('#cfcabc', glow=.25)
    for x in (-13, 13):
        loft([(-30, x, 12, 3, 2), (30, x, 12, 3, 2)], ink('#f6f1e2', .7, glow=.2), None, line=wide(.3))
    box(-7, 7, 9, 30, 14, '#8a8478', 1, 0)
    sitters.light()
    look = Look(flesh='#e6ac86', lid='#c18668', locks='#ece6d8', brows='#8f8578', hair='fringe', gaze=-.4, jaw=1.08, smile=-.5, eyes=1.28, brow=2.8)
    trunk, root, _, cloth = sitters.figure((0, 0, -4.8), 1.48, look, Dress('#24409a', '#1c3480', chalk='', cut='tunic'), turn=0, face=5)
    sitters.sides(cloth, root)
    # Full dress: epaulettes, gold buttons, a lanyard and two rows of ribbons.
    gold = ink('#f0c03c', .35, .3, glow=.15)
    front = lambda x, z, lift: (x, float(sitters.chest(x, z))-lift, z)
    for s in (-1, 1):
        k.ball((s*7.0, -.2, -.7), (2.1, 2.6, .55), gold, trunk, line=wide(.35))
        for i in range(6):
            x = s*(5.6+i*.62)
            cord([(x, -2.5+.1*i, -.9), (x, -2.7+.1*i, -2.0)], .24, gold, trunk, line=0)
        plate([(s*.5, 2.6), (s*1.7, 2.4), (s*1.7, 1.5), (s*.5, 1.5)], -1.75, .2, gold, trunk, .08, line=wide(.2))
    for z in (-.6, -2.6, -4.6, -6.6):
        k.ball(front(0, z, .25), (.5, .3, .5), gold, trunk, line=wide(.15))
    for i, tone in enumerate(('#d8281a', '#f0c03c', '#fbf4e4', '#d8281a')):
        for z in (-3.0, -4.1):
            at_ = front(3.6+i*.8, z, .15)
            plate([(at_[0]-.38, z-.42), (at_[0]+.38, z-.42), (at_[0]+.38, z+.42), (at_[0]-.38, z+.42)], at_[1]-.15, .2, ink(tone, .6, glow=.2), trunk, .03, line=0)
    cord(curve([front(-6.0, -1.0, .5), front(-5.0, -4.6, .6), front(-2.2, -5.4, .5), front(-.3, -2.8, .4)], 8), .24, gold, trunk, line=wide(.15))


def black_hat(cutout=False):
    if not cutout:
        wall('#77787a')
        halo(0, 4, 18, '#a9abac', 15.9, .9)
    return bust('#22232a', shirt='#fbf6ea', tie='#17181d', hat=('#1c1d23', '#0e0f13'), tilt=(4, 0, 0), lift=0., turn=10)


def fed():
    wall('#e4e0d4', glow=.2)
    for i in range(7):
        box(-30, 30, 15-i*4.6-2.3, 15-i*4.6, 14, '#c8281a', 1, 0, glow=.15)
    box(-30, -3.0, 2, 30, 13, '#22409a', 1, 0, glow=.1)
    for i, x in enumerate((-13, -8.6, -4.6)):
        for z in (4.6, 9.2, 13.6):
            spike(x, z, 5, 1.7, .75, 12.4, '#fff8ec', pi/2)
    black_hat(True)


def hood():
    black_hat()


def hood_cut():
    black_hat(True)


def constable(cutout=False):
    if not cutout:
        wall('#8c8e90')
        halo(0, -2, 18, '#e4e2dc', 15.9, .9)
    navy = '#22356e'
    root = person((0, 0, 5.4), 4.3, navy, shirt=navy, tie=navy, turn=(4, 0, -6))
    cap(root, '#263c7c')
    gold = ink('#f0c040', .3, .2, glow=.2)
    for z in (-2.4, -3.5, -4.6):
        k.ball((0, -1.44, z), (.22, .1, .22), gold, root, line=0)
    spike(6.2, -5.4, 5, 2.4, 1.05, -7.2, '#f8e8a8', pi/2, .3, .5)
    arm(None, [(9.8, -2, -5.4), (12.4, -6, -13), (3.6, -10, -10.4)], '#2b4486', r=2.6, tip=2.0, fist=2.0)
    cord([(-8.4, -11, -.4), (6.0, -12, -14.0)], lambda t: 1.5-.4*t, ink('#e08a24', .35), None, line=wide(.5))
    arm(None, [(-9.8, -2, -5.4), (-12.4, -6, -12), (-4.4, -11, -5.4)], '#2b4486', r=2.6, tip=2.0, fist=2.0)


def cop():
    constable()


def cop_cut():
    constable(True)


def faith():
    """A priest's folded hands."""
    wall('#3a3438')
    halo(0, 10, 16, '#7a6a5c', 15.9, .9)
    robe = '#17171c'
    loft([(-30, 0, 5, 17, 6), (0, 0, 5, 16.5, 6), (11, 0, 5, 12, 5), (18, 0, 5, 6, 3.5)], ink(robe, .8, glow=.05), None, line=wide(.5), square=.85)
    box(-3.6, 3.6, 11.4, 20, -2, '#fbf6ea', 1.4, .5, .4, glow=.3)
    gold = ink('#f0c03c', .3, .3, glow=.15)
    box(-.75, .75, 1.6, 9.4, -3.4, gold, .8, .2, .3)
    box(-2.6, 2.6, 5.6, 7.1, -3.6, gold, .8, .2, .3)
    for s in (-1, 1):
        arm(None, [(s*17, -1, -8), (s*12.4, -6, -13), (s*4.6, -9, -9.4)], '#26262e', r=4.2, tip=3.4, cuff=None, fist=0)
        loft([(-10.6, s*4.2, -9.4, 3.4, 3.0), (-7.8, s*3.4, -9.8, 3.0, 2.7)], ink('#fbf6ea', .8, glow=.25), None, line=wide(.35))
    lit = ink('#e6b080', .6, glow=.22)
    for s in (-1, 1):
        k.fuse([k.ball((s*1.7, -10.6, -5.4), (2.5, 2.2, 3.4), lit, line=0), cord([(s*2.2, -10.6, -9.4), (s*1.6, -10.8, -4.0)], 2.1, lit, line=0)], .25, lit, None,
               line=wide(.5))
        for i in range(3):
            cord(curve([(s*(1.0+i*1.35), -11.4-i*.2, -4.4), (s*(.8+i*1.1), -11.8-i*.2, -.4), (s*(.55+i*.7), -11.4-i*.2, 2.6-i*.7)], 6), .88, lit, None, line=wide(.32))
        cord(curve([(s*3.2, -12.4, -6.0), (s*1.4, -13.4, -3.8), (s*.5, -13.2, -1.8)], 6), 1.0, lit, None, line=wide(.32))


def newsman():
    wall('#d4d4d0', glow=.2)
    person((0, 1, 6.4), 3.9, '#2f3f7c', shirt='#fbf6ea', tie='#a2281c', hat=('#33343c', '#16171c'), turn=(4, 0, -8), tilt=(4, 0, 0))
    pad = at(.6, -9, -8.0, 1, (-14, 8, 0))
    box(-5.4, 5.4, -6.4, 6.0, 0, '#f6cf3c', .8, .3, .55, pad, glow=.2)
    for z in (2.6, 0, -2.6) if not o.small else (2.0, -2.0):
        box(-3.8, 3.8, z-.5, z+.4, -.5, '#a8842c', .3, 0, 0, pad)
    for x in (-3.6, -1.2, 1.2, 3.6):
        cord([(x, -.4, 5.2), (x, -.4, 7.0)], .4, ink('#5a5c60', .4), pad, line=0)
    arm(None, [(-9, -2, -3.4), (-11.4, -6, -11.4), (-5.4, -10.4, -9.4)], '#3a4c90', r=2.4, tip=1.9, fist=2.0)
    arm(None, [(9, -2, -3.4), (11.6, -6, -10.4), (6.6, -11.4, -5.4)], '#3a4c90', r=2.4, tip=1.9, fist=2.0)
    cord([(7.4, -13, -2.0), (3.0, -13, -8.4)], .62, ink('#c8281a', .4), None, line=wide(.3))


def judge():
    wall('#d8d2c6', glow=.2)
    for x in (-12, 12):
        loft([(-30, x, 12, 3.4, 2), (30, x, 12, 3.4, 2)], ink('#efe9dc', .7, glow=.15), None, line=wide(.25))
    root = bust('#1d1c22', shirt='#fbf6ea', tie='#fbf6ea', turn=-6)
    wig = ink('#ded6c4', .8, glow=.12)
    for s in (-1, 1):
        for i in range(5):
            k.ball((s*(1.12+.05*i), -.05, .62-i*.52), (.40, .62, .32), wig, root, line=wide(.3))
    k.ball((0, .1, .92), (1.02, .98, .52), wig, root, line=wide(.35))
    for s in (-1, 1):
        plate([(s*.35, -1.55), (s*2.45, -2.15), (s*2.3, -2.75), (s*.7, -2.5)], -1.32, .3, ink('#c8541c', .7), root, .08, line=wide(.35))
    mallet = at(5.0, -10, -10.0, 1, (0, -30, 0))
    cord([(-9, 0, 0), (2, 0, 0)], .8, ink('#8a4a20', .4), mallet, line=wide(.4))
    cord([(3.4, 0, -3.8), (3.4, 0, 3.8)], 2.3, ink('#a8602c', .4), mallet, line=wide(.5))
    blob((-3.6, -10, -13.2), (2.4, 2, 2.2), SKIN, line=.4)


def counsel():
    wall('#ece8dc', glow=.25)
    box(-10.6, 10.6, -6, 30, 14, '#2f8f96', 1, .2, .3, glow=.12)
    box(-.5, .5, -6, 30, 13.4, '#ece8dc', .5, 0)
    sitters.light()
    look = Look(flesh='#dfa47c', lid='#ba7e5c', locks='#1d191c', hair='parted', gaze=.8, jaw=.96, smile=.7, eyes=1.28, brow=2.8)
    _, root, _, cloth = sitters.figure((0, 0, -4.8), 1.48, look, Dress('#6a3820', '#7e4629', silk='#2c1a14', chalk=''), turn=8, face=-12)
    sitters.sides(cloth, root)


def boss():
    wall('#7c7d82')
    halo(0, 4, 18, '#acaeb0', 15.9, .9)
    root = bust('#1f2026', shirt='#fbf6ea', tie='#17181d', hat=('#1b1c22', '#e8e4d8'), tilt=(2, 0, 0), turn=-8)
    fur = ink('#c8a63c', .9, glow=.08)
    for s in (-1, 1):
        loft([(-5.2, s*2.0, -.5, .95, 1.0), (-3.4, s*1.95, -.5, .95, 1.05), (-2.1, s*1.55, -.45, .7, .9), (-1.75, s*1.2, -.3, .4, .6)], fur, root, line=wide(.45))


def clerk():
    wall('#8a8c90')
    halo(0, 4, 18, '#b8babc', 15.9, .9)
    root = bust('#5b5e66', shirt='#fbf6ea', tie='#23262e', locks='#1c1a1e', turn=-10)
    plate([(1.0, -2.9), (1.9, -2.9), (1.75, -2.35), (1.45, -2.65), (1.2, -2.3)], -1.45, .2, ink('#fbf6ea', .7, glow=.3), root, .02, line=wide(.2))


def grocer():
    wall('#1f1a1c')
    for x0, x1 in ((-30, -10.4), (10.4, 30)):
        box(x0, x1, -30, 30, 10, '#a86a3c', 2, .3, .4)
    box(-9.4, 9.4, -30, -9.4, 12, '#6a6e74', 1, 0)
    sitters.light()
    look = Look(flesh='#e2a67c', lid='#bd8060', locks='#2a2024', hair='parted', gaze=-.7, smile=1.4, eyes=1.3, brow=2.8)
    shirt = '#f3eee0'
    trunk, root, _, cloth = sitters.figure((0, 0, -.8), 1.12, look, Dress(shirt, shirt, chalk='', cut='shirt'), turn=0, face=9)
    green = ink('#2f7a44', .8, glow=.12)
    front = [(x, float(sitters.chest(x, z))-.35, z) for x, z in ((-3.2, -2.4), (3.2, -2.4), (3.8, -6.4), (7.4, -7.4), (8.4, -18), (-8.4, -18), (-7.4, -7.4), (-3.8, -6.4))]
    plate([(x, z) for x, _, z in front], -4.5, .8, green, trunk, .3, line=wide(.4))
    for s in (-1, 1):
        cord([(s*2.8, -4.0, -2.6), (s*3.0, -2.6, .2), (s*2.6, 0, 2.0)], .32, green, trunk, line=wide(.2))
    hip = [(-5.0, 1.0, -3.2), (-6.9, .9, -3.1), (-8.6, -.6, -5.6), (-9.0, -2.4, -8.6), (-6.8, -4.6, -10.2), (-4.4, -5.4, -10.0)]
    broom = [(5.0, 1.0, -3.2), (6.9, .9, -3.1), (8.4, -.8, -5.8), (9.6, -3.4, -8.0), (9.6, -5.6, -4.6), (8.8, -6.4, -1.4)]
    for i, path in enumerate((hip, broom)):
        sitters.sleeve(path, sitters.girth, cloth, root, 1.2+i)
    cord([(8.8, -7.4, -18), (8.4, -7.4, 9)], .55, ink('#c08a4c', .5), root, line=wide(.35))
    box(6.8, 12.6, 6.6, 11.8, -9.4, '#d8a24c', 1.6, .4, .45)
    hand((-3.0, -6.4, -9.8), 1.2, (180, 0, 0), skin=look.palm, curl=(.3, .34, .38, .4), thumb=(38, .3), spread=5, cuff=None, flip=-1, line=.4, parent=root)
    hand((8.9, -8.2, .2), 1.15, (180, 250, 0), skin=look.palm, curl=(.75, .78, .8, .8), thumb=(30, .6), spread=3, cuff=None, flip=1, line=.4, parent=root)


def witness():
    """Somebody at a lit window."""
    dim(.4, .8, .6)
    wall('#0c0c12')
    box(-8.6, 9.4, -10, 14, 12, '#ffe894', .6, 0, glow=1.)
    for a in ((-.2, 1.2, -10, 14), (-8.6, 9.4, 4.4, 5.8)):
        box(*a, 11, '#1a1614', .8, .1)
    curtain = ink('#24368e', .8, glow=.2)
    loft([(-30, -10.6, 8, 3.8, 2.4), (30, -8.4, 8, 3.8, 2.4)], curtain, None, line=wide(.3))
    loft([(-30, -13.8, 7, 3.0, 2.4), (30, -12.4, 7, 3.0, 2.4)], ink('#1c2a70', .8, glow=.15), None, line=0)
    night = '#201c1e'
    person((5.4, 0, .6), 4.6, night, shirt=night, tie=night, hat=(night, '#141214'), turn=(4, 0, -64), eyes=False, skin='#4a3428', line=.3)
    arm(None, [(0, -5, -8), (-4.6, -7, -9.4), (-6.8, -7, -2.6)], '#2c2628', skin='#c88a5c', r=2.3, tip=1.7, cuff=None, fist=1.9, line=.3)


def jury():
    wall('#4e1512')
    halo(0, 4, 18, '#8a2a20', 15.9, .8)
    rows = ((7.4, 6, 2.15, ('#d8d4c8', '#2c3a5c', '#6e2a20', '#3c4a34')), (-5.6, 0, 2.4, ('#2a2a32', '#8a5a34', '#5c6a78', '#e0d8c4')))
    hats = (None, ('#2c2a30', '#8c8c90'), None, ('#6a4a30', '#2c1a12'), ('#8a8c92', '#2c2c32'), None, ('#23242a', '#e0dcd0'), None)
    n = 4 if not o.small else 3
    for r, (z, y, s, coats) in enumerate(rows):
        for i in range(n):
            x = (i-(n-1)/2)*(7.4 if n == 4 else 9.6)
            hat = hats[r*4+i]
            person((x, y, z), s*(1 if n == 4 else 1.25), coats[i], hat=hat, locks=None if hat else ('#5a3418', '#1f1a1c', '#a8803c')[(i+r) % 3], eyes=False,
                   turn=(4, 0, 0), line=.35)
        box(-30, 30, z-9.4, z-5.6, y-5, '#a8642c', 3, .3, .45)


# --- places and things -----------------------------------------------------

def _writer(scale=1., where=(0, 0, 0)):
    root = at(*where, scale, (16, 0, 0))
    body, dark = ink('#3a3a40', .35, .2), ink('#1c1c20', .4)
    box(-9, 9, 8.0, 15.4, 5, '#fbf6e6', .5, .1, .5, root, glow=.3)
    for z in (13.4, 11.4) if not o.small else (12.4,):
        box(-6.4, 5.0, z-.4, z+.3, 4.6, '#9a948a', .3, 0, 0, root)
    cord([(-12, 3, 7.6), (12, 3, 7.6)], 2.3, dark, root, line=wide(.5))
    for s in (-1, 1):
        cord([(s*12, 3, 7.6), (s*13.8, 3, 7.6)], 1.6, ink('#b8a070', .4, .3), root, line=wide(.4))
    plate([(-11, 5.4), (11, 5.4), (12.6, -11.4), (-12.6, -11.4)], 0, 8, body, root, .8, line=wide(.6))
    cream = ink('#f4ead0', .6, glow=.25)
    rows, n = (3, 6) if not o.small else (2, 5)
    for j in range(rows):
        for i in range(n):
            x = (i-(n-1)/2)*(20.4/n)+(j % 2)*.6
            z = 2.6-j*(4.0 if rows == 3 else 5.4)
            k.ball((x, -1.2, z), (1.35, .8, 1.35) if n == 6 else (1.75, .9, 1.75), cream, root, line=wide(.3))
    box(-6.4, 6.4, -10.2, -8.2, -1.2, cream, 1, .4, .35, root)


def typewriter():
    wall('#9a1c1a')
    halo(-4, 8, 18, '#c83a2c', 15.9, .8)
    _writer(.98, (0, 0, -1.4))


def _wheel(where, r, line=.6, tone='#4a4438'):
    root = at(*where)
    n, pts = 8, []
    for i in range(n):
        a = 2*pi*i/n
        for da, q in ((-.24, .80), (-.17, 1.), (.17, 1.), (.24, .80)):
            pts.append((r*q*cos(a+da), r*q*sin(a+da)))
    iron = ink(tone, .45, .3)
    plate(pts, 0, 4, iron, root, .5, line=wide(line))
    n = 36
    cord([(.60*r*cos(2*pi*i/n), -.8, .60*r*sin(2*pi*i/n)) for i in range(n)], .11*r, ink('#6e6654', .4, .3), root, closed=True, line=wide(.3))
    round_plate(0, 0, .30*r, -1.4, '#f4f1ea', 1, .1, .5, root, glow=.3)


def gear():
    wall('#eeece4', glow=.3)
    _wheel((0, 0, 0), 13.4)


def works():
    """Office and workshop in one: everybody who owns a business."""
    wall('#eeece4', glow=.3)
    shape([(-30, 30), (30, 30), (-30, -30)], 14, '#a81e1a', 1, 0)
    crop(1.06)
    _writer(.74, (-3.6, 4, 3.6))
    _wheel((6.0, -10, -5.6), 9.4)


def globe():
    wall('#07080e')
    dim(1.1, .3, .4)
    sea, land = ink('#2f7ab8', .35), ink('#7fc0a8', .6)
    root = at(-2.0, 0, 1.0, 1, (10, -20, 0))
    k.ball((0, 0, 0), (12.2,)*3, sea, root, line=0)
    for lon, lat, w, h in ((-40, 34, 5.2, 3.8), (-22, 14, 3.4, 3.4), (-6, -20, 3.6, 5.0), (24, 40, 4.4, 3.0), (34, 8, 4.0, 4.6), (52, 30, 3.0, 2.4), (6, 62, 3.4, 1.8)):
        a, b = lon*pi/180, lat*pi/180
        p = Vector((sin(a)*cos(b), -cos(a)*cos(b), sin(b)))
        spot = at(*(p*11.7), 1, (0, 0, 0), root)
        spot.rotation_euler = p.to_track_quat('Z', 'Y').to_euler()
        k.ball((0, 0, 0), (w, h, .9), land, spot, line=0)
    halo(-2, 1, 15.4, '#4a90c8', 12, .55)


def house():
    """A gabled home behind a white fence."""
    look(6)
    wall('#4a5a66')
    halo(-6, 10, 18, '#8a9aa4', 15.9, .8)
    box(-40, 40, -40, -8, 11, '#5e6a34', 1, 0)
    cream = ink('#e6d0a4', .8, glow=.08)
    plate([(-11.4, -11), (-1.4, -11), (-1.4, 4.4), (-6.4, 11.8), (-11.4, 4.4)], 1, 6, cream, None, .2, line=wide(.5))
    plate([(-1.4, -11), (13.6, -11), (13.6, 2.4), (-1.4, 2.4)], 3, 5, ink('#cdb488', .8), None, .2, line=wide(.5))
    roof = ink('#3a3236', .7)
    plate([(-1.8, 2.0), (15.4, 2.0), (12.2, 11.4), (-5.4, 11.4)], 1.6, 1.4, roof, None, .2, line=wide(.5))
    for s in (-1, 1):
        cord([(-6.4, .4, 12.4), (-6.4+s*6.4, .4, 3.0)], .95, roof, None, line=wide(.4))
    for x, z in ((-6.4, 3.6), (3.4, -2.6), (9.6, -2.6)):
        box(x-1.8, x+1.8, z-2.2, z+2.2, .6 if x < 0 else 2.4, '#fff0b0', .6, .1, .35, glow=.5)
    box(-8.2, -4.6, -11, -3.4, .4, '#7a3a20', .8, .1, .35)
    white = ink('#fbf6ea', .7, glow=.25)
    for i in range(9 if not o.small else 7):
        x = -14+i*(3.5 if not o.small else 4.7)
        plate([(x-.85, -15), (x+.85, -15), (x+.85, -7.6), (x, -6.4), (x-.85, -7.6)], -6, .7, white, None, .1, line=wide(.35))
    for z in (-13, -9.4):
        box(-20, 20, z-.6, z+.6, -5.6, white, .5, .1, .25)


def doll():
    wall('#c4ccc8', glow=.15)
    straw = ink('#a89a34', .9, glow=.08)
    n = 40
    for r, w in ((13.4, 3.0), (9.8, 3.4)):
        cord([(1+r*cos(t), 6-r*.05, 1.4+r*sin(t)) for t in (.05*pi+.95*pi*i/n for i in range(n+1))], w, straw, None, line=wide(.45))
    k.ball((.4, 0, -1.6), (10.4, 9, 10.0), ink('#f6f1ea', .3, glow=.2), None, line=wide(.6))
    for x in (-4.0, 4.6):
        k.ball((x, -8.6, .8), (1.7, 1.2, 1.9), ink('#23264a', .2), None, line=0)
        k.ball((x-.5, -9.8, 1.5), (.5, .3, .5), ink('#ffffff', .3, glow=.8), None, line=0)
    cord(curve([(-5.4, -7.6, -4.6), (-1.6, -9.6, -6.8), (3.0, -9.4, -6.6), (6.6, -7.2, -3.8)], 8), .8*o.unit**.5, ink('#c8201a', .5, glow=.15), None, line=0)
    for x in (-6.6, 7.2):
        k.ball((x, -6.8, -2.8), (1.7, .8, 1.3), ink('#ee9a86', .7, glow=.3), None, line=0)


def soup():
    """A bowl of hot soup, held out with both hands."""
    look(34)
    wall('#6a7a34', y=22)
    halo(0, 8, 20, '#9aa84a', 21.9, .7)
    loft([(-5.4, 0, 0, 6, 6), (-2.4, 0, 0, 10, 10), (2.0, 0, 0, 12.4, 12.4), (3.0, 0, 0, 12.8, 12.8)], ink('#efe9da', .35, glow=.15), None, line=wide(.6))
    loft([(2.9, 0, 0, 11.0, 11.0), (3.4, 0, 0, 11.0, 11.0)], ink('#e06a1c', .25, glow=.25), None, line=wide(.3))
    for x, y in ((-4, 2), (3.4, 4), (2, -4), (-3.4, -4.6), (6, -1)):
        k.ball((x, y, 3.6), (1.3, 1.3, .5), ink('#f6b04a', .3, glow=.3), None, line=0)
    lit = ink('#e2ab78', .6, glow=.22)
    for s in (-1, 1):
        k.fuse([k.ball((s*11.6, -6.6, -2.4), (3.6, 4.4, 2.8), lit, line=0), cord([(s*12, -7, -2.6), (s*17, -14, -5)], 3.0, lit, line=0)], .3, lit, None, line=wide(.5))
        for i in range(3):
            cord(curve([(s*(12.4-i*2.6), -5.0-i*2.6, -2.0), (s*(12.8-i*2.6), -5.8-i*2.6, 1.6), (s*(11.2-i*2.5), -4.6-i*2.5, 3.6)], 6), 1.35, lit, None, line=wide(.35))


def refusal():
    wall('#38090a')
    halo(0, 0, 18, '#a81a16', 15.9, 1.)
    cord([(12.2*cos(2*pi*i/48), 4, 12.2*sin(2*pi*i/48)) for i in range(48)], 1.3, ink('#17080a', .4), closed=True, line=0)
    dollar((0, 0), 9.6, line=.8, y=-2)


def hearth():
    wall('#2a4a30')
    halo(0, 12, 18, '#4a7a4a', 15.9, .8)
    stone, dark = '#7a746c', '#5c5650'
    for x in (-11, 11):
        for i in range(5):
            z = -14+i*4.4
            box(x-3.0-(i % 2)*.6, x+3.0+(i % 2)*.6, z, z+4.0, 2, stone if (i+(x > 0)) % 2 else '#8c867c', 6, .5, .35)
    box(-15.4, 15.4, 7.6, 11.6, 0, '#a07a50', 8, .5, .55)
    box(-9.4, 9.4, 3.6, 7.6, 2, dark, 6, .5, .35)
    box(-8, 8, -16, 3.8, 11, '#120c0c', 1, 0)
    halo(0, -8, 11, '#e0641c', 10.6, .9)
    flame(-3.2, 6, -12.4, 11, 3.4, -.05)
    flame(3.4, 6, -12.4, 9.4, 3.2, .06)
    flame(0, 4.6, -12.8, 13.4, 3.8, 0)
    for x, a in ((-2.4, 14), (2.4, -14)):
        log = at(x, 2, -12.6, 1, (0, a, 0))
        cord([(-5.4, 0, 0), (5.4, 0, 0)], 1.4, ink('#5a3018', .7), log, line=wide(.4))
    lamp((0, -4, -5), 2600, '#ff9a3c', 2)
    for x, tone in ((-7.4, '#d8a23c'), (7.4, '#d8a23c')):
        loft([(11.6, x, 1, 1.4, 1.4), (13.4, x, 1, 1.0, 1.0), (15.0, x, 1, 1.5, 1.5)], ink(tone, .3, .3), None, line=wide(.3))


def civic():
    look(3)
    wall('#23242a')
    halo(0, 8, 18, '#5c6068', 15.9, .9)
    lit, stone = '#c9c4b6', '#a49e90'
    box(-40, 40, -40, -12, 8, '#6a665c', 2, .2)
    for i, w in enumerate((14.6, 13.2, 11.8)):
        box(-w, w, -13.4+i*1.6, -11.8+i*1.6, 1+i, lit if i % 2 else stone, 6, .2, .4)
    box(-11.4, 11.4, -8.6, 5.0, 8, '#1d1a1c', 1, .1)
    box(-2.6, 2.6, -8.6, 1.2, 7, '#8a2a1c', 1, .1, .3)
    for x in (-10.4, -5.0, 5.0, 10.4):
        cord([(x, 3, -8.6), (x, 3, 4.6)], 1.45, ink(lit, .7, glow=.1), None, line=wide(.45))
    box(-13.6, 13.6, 4.8, 7.4, 1, lit, 6, .3, .5)
    plate([(-14.6, 7.2), (14.6, 7.2), (0, 14.2)], 0, 6, ink(lit, .7, glow=.1), None, .5, line=wide(.6))
    plate([(-9.6, 8.4), (9.6, 8.4), (0, 12.6)], -.5, 1, ink('#7c776c', .8), None, .2, line=0)


def portrait():
    wall('#5c2a1a')
    gold = k.foil((.05, '#5a2f14'), (.34, '#96582a'), (.60, '#c98a48'), (.86, '#f0c88a'), (.97, '#fff0cc'))
    for a, b in (((-14.4, -14.4, 14.4, -10.4), 0), ((-14.4, 10.4, 14.4, 14.4), 0), ((-14.4, -14.4, -10.4, 14.4), 0), ((10.4, -14.4, 14.4, 14.4), 0)):
        box(a[0], a[2], a[1], a[3], -8+.02*(a[0] > 0)+.04*(a[1] > 0), gold, 3, 1.1, .6)
    box(-10.6, 10.6, -10.6, 10.6, 8, '#1d1418', 1, 0)
    halo(3, 4, 12, '#5a4438', 7.8, .9)
    root = person((0, 0, 2.6), 4.2, '#4a78b0', shirt='#dce6ee', tie='#dce6ee', locks='#8a6a4c', turn=(4, 0, 26), skin='#d8a884')
    k.ball((0, -1.2, -2.0), (.8, .3, .42), ink('#dce6ee', .7, glow=.2), root, line=wide(.3))


def land():
    wall('#d6ecf2', glow=.4)
    halo(9, 12, 18, '#6cc0d8', 15.9, .9)
    for x, z, w in ((-7, 9.4, 4.6), (-2.6, 10.8, 3.4), (-10.6, 10.6, 3.0)):
        blob((x, 13, z), (w, 1, 1.9), '#ffffff', glow=.6)
    for pts, tone, y in (([(-30, 2.4), (-12, 5.4), (-2, 2.0), (10, 5.8), (30, 3)], '#6e5c34', 10), ([(-30, -1), (-8, -2.6), (4, 1.0), (30, 1.4)], '#8c6a34', 6),
                         ([(-30, -8), (-6, -10.4), (10, -5.0), (30, -4)], '#6a4c24', 0)):
        top = curve(pts, 8)
        shape([(p.x, p.y) for p in top]+[(30, -40), (-30, -40)], y, tone, 1, .2, .3)
    shape([(-30, -7.6), (-11, -7.0), (-3, -9.4), (-9, -12), (-30, -12.8)], -2, '#4a90c0', .6, .1, .3, glow=.2)
    post = at(6.4, -6, -8.4, 1)
    box(-.7, .7, -6, 7, 0, '#8a5a30', 1.2, .2, .35, post)
    box(-5.0, 5.0, 2.0, 8.0, -1, '#fbf4e0', 1, .3, .5, post, glow=.25)
    for z, w in ((6.2, 3.4), (4.2, 2.6)):
        box(-w, w, z-.5, z+.4, -1.5, '#a8301e', .4, 0, 0, post)


def presskit():
    wall('#6e1814')
    halo(0, 4, 18, '#9a2c22', 15.9, .8)
    leaf = at(3.0, 4, -6.4, 1, (0, 24, 0))
    box(-9.8, 9.8, -10, 8, 0, '#cfd2ce', .6, .2, .55, leaf, glow=.15)
    box(-7.8, 7.8, 4.0, 6.4, -.6, '#3a3c40', .4, 0, 0, leaf)
    for z in (1.0, -2.0, -5.0):
        box(-7.8, 7.8, z-.7, z+.5, -.6, '#8c9094', .4, 0, 0, leaf)
    cam = at(-5.0, -5, 6.0, 1, (0, -8, 0))
    box(-7.4, 7.4, -5.4, 5.0, 0, '#2a2a30', 5, .8, .6, cam)
    box(-3.4, 3.4, 4.6, 7.4, 1, '#3a3a42', 3, .5, .5, cam)
    round_plate(0, -.4, 4.0, -1.4, '#9aa0a6', 1.6, .4, .5, cam, metal=.3, rough=.3)
    round_plate(0, -.4, 2.6, -2.0, '#1a2436', .8, .2, .2, cam, rough=.15)
    round_plate(7.6, 6.4, 3.0, 0, '#e8ecee', 1.4, .4, .5, cam, rough=.2, glow=.3)


def gazette():
    wall('#6e1814')
    halo(0, 4, 18, '#9a2c22', 15.9, .8)
    leaf = at(0, 0, 0, 1, (0, 30, 0))
    box(-9.8, 9.8, -13.4, 13.4, 0, '#dadcd6', .8, .3, .6, leaf, glow=.2)
    box(-7.8, 7.8, 8.4, 11.6, -.6, '#33353a', .4, 0, 0, leaf)
    box(-7.8, 0, .6, 6.8, -.6, '#5a5e66', .4, .1, .2, leaf)
    round_plate(-3.9, 4.0, 1.8, -1.1, '#c4c8c8', .4, 0, 0, leaf)
    for z in (5.6, 3.2, .8):
        box(1.8, 7.8, z-.7, z+.5, -.6, '#8c9094', .4, 0, 0, leaf)
    for z in (-2.6, -5.4, -8.2, -11.0):
        box(-7.8, 7.8 if z > -10 else 2, z-.7, z+.5, -.6, '#8c9094', .4, 0, 0, leaf)


def clock():
    wall('#2c0a0a')
    halo(0, 2, 18, '#7a1c16', 15.9, .9)
    wood = ink('#7a3a1c', .35)
    pts = [(-13.4, -12)]+[(-9.6+0*i, 2) for i in range(1)]+[(10*cos(t), 3+10*sin(t)) for t in (pi-pi*i/16 for i in range(17))]+[(13.4, -12)]
    plate(pts, 0, 5, wood, None, .7, line=wide(.6))
    box(-14.4, 14.4, -14.4, -11.4, -1, '#5a2812', 7, .5, .55)
    gold = ink('#e8b43c', .3, .4)
    cord([(7.6*cos(2*pi*i/40), -.6, 3+7.6*sin(2*pi*i/40)) for i in range(40)], .8, gold, closed=True, line=wide(.35))
    round_plate(0, 3, 7.2, -.8, '#f0f2f6', .6, .1, 0, glow=.35)
    for i in range(12 if not o.small else 4):
        a = 2*pi*i/(12 if not o.small else 4)
        blob((5.8*cos(a), -1.2, 3+5.8*sin(a)), .55*o.unit**.4, '#33406e')
    for a, w, r in ((pi*.62, .62, 4.0), (pi*.06, .5, 5.2)):
        cord([(0, -1.6, 3), (r*cos(a), -1.6, 3+r*sin(a))], w*o.unit**.4, ink('#1c2030', .4), None, line=0)
    for x in (-8.4, 8.4):
        blob((x, -1.8, -8.6), 1.2, gold, line=.25)


def roadster():
    look(14)
    wall('#8e9298')
    halo(-8, 10, 18, '#f0eee6', 15.9, 1.)
    car = at(0, 0, -1.6, 1, (0, 0, -36))
    red, chrome, black = ink('#d8201c', .2), ink('#d8dde0', .2, .5), ink('#17181c', .5)
    shape([(-13, -5), (13.4, -5), (14.4, -1.6), (13.4, 2.0), (3.6, 3.4), (-1.4, 3.4), (-12.4, 2.4), (-13.6, -1)], -5.4, red, 11, .9, .6, car)
    shape([(-9.6, 2.6), (2.6, 3.0), (.6, 8.6), (-7.6, 8.8)], -4.6, black, 9.4, .7, .55, car)
    shape([(-7.4, 3.4), (-3.0, 3.6), (-3.4, 7.6), (-6.4, 7.6)], -5.0, '#cfe4ec', .6, .1, .2, car, glow=.4)
    shape([(-2.0, 3.6), (1.6, 3.6), (.2, 7.6), (-2.0, 7.6)], -5.0, '#cfe4ec', .6, .1, .2, car, glow=.4)
    for x in (-8.4, 8.6):
        wheel = at(x, -5.8, -5.2, 1, (90, 0, 0), car)
        loft([(-.6, 0, 0, 3.6, 3.6), (1.4, 0, 0, 3.6, 3.6)], black, wheel, line=wide(.45))
        loft([(1.4, 0, 0, 2.0, 2.0), (1.8, 0, 0, 1.6, 1.6)], chrome, wheel, line=0)
        cord(curve([(x-4.4, -5.6, -4.6), (x-2.6, -5.8, -1.2), (x+2.4, -5.8, -1.2), (x+4.6, -5.6, -4.6)], 6), 1.1, red, car, line=wide(.4))
    grille = at(14.0, 0, -1.0, 1, (0, 0, 90), car)
    box(-3.6, 3.6, -3.6, 3.4, -.8, chrome, 1.4, .6, .5, grille)
    for x in (-5.4, 5.4):
        k.ball((x, -.6, .6), (1.7, 1.3, 1.7), ink('#fff4c4', .2, glow=.5), grille, line=wide(.4))
    box(-6.4, 6.4, -5.6, -4.2, -1.6, chrome, 1.2, .3, .4, grille)


def _tower(cutout=False):
    """A brown building seen from its corner: six edges for a gang's colours."""
    look(32)
    if not cutout:
        wall('#6e6048', y=30)
        halo(0, 4, 20, '#8e7e5c', 29.9, .8)
    root = at(0, 0, -1.6, 1, (0, 0, 45))
    brick, stone = '#7a5436', '#a07c54'
    box(-8.4, 8.4, -9.6, 7.0, -8.4, brick, 16.8, .3, .5, root)
    box(-9.0, 9.0, 6.4, 8.8, -9.0, stone, 18, .3, .5, root)
    roof = at(0, 0, 8.9, 1, (-90, 0, 0), root)
    box(-7.8, 7.8, -7.8, 7.8, -.3, '#5a4632', .4, .1, .2, roof)
    for side in (0, 90):
        face = at(0, 0, 0, 1, (0, 0, side), root)
        for x in ((-5.2, 0, 5.2) if not o.small else (-4, 4)):
            for z in ((-6.0, -1.4, 3.2) if not o.small else (-5, 2)):
                box(x-1.4, x+1.4, z-1.5, z+1.5, -8.7, '#e8c878' if (x+z) > 0 else '#2c2420', .5, .1, .2, face, glow=.25)


def block():
    _tower()


def block_cut():
    _tower(True)


def store():
    look(3)
    wall('#c9803c')
    halo(0, 10, 18, '#f0b060', 15.9, .8)
    box(-14, 14, -12, 12, 6, '#a85a2c', 3, .3, .5)
    box(-13, 13, 7.4, 11, 4, '#5a2a18', 2, .3, .4)
    for x0, x1 in ((-12, -4), (4, 12)):
        box(x0, x1, -8, 1.4, 5, '#bfe0ea', .8, .2, .4, glow=.35)
    box(-2.8, 2.8, -12, 1.4, 5, '#4a2414', .8, .1, .4)
    for i in range(8):
        x = -14+i*3.5
        shape([(x, 6.6), (x+3.5, 6.6), (x+3.5, 2.0), (x, 2.0)], 1-.01*(i % 2), '#d8301e' if i % 2 else '#fbf4e4', 1, .1, .25, glow=.15)
    box(-40, 40, -40, -12, 4, '#d8b88c', 1, 0)


def factory():
    wall('#7ab0d0', glow=.2)
    halo(-6, 10, 18, '#f0ece0', 15.9, .9)
    brick = '#c8581e'
    for x, h in ((-10.4, 13.6), (-5.0, 11.4)):
        loft([(-12, x, 8, 1.9, 1.9), (h, x, 8, 1.5, 1.5)], ink('#a8421a', .7), None, line=wide(.45))
        blob((x+1.6, 7, h+1.6), (2.6, 1.4, 1.4), '#f0ede6', line=0, glow=.4)
    for i in range(3):
        x = -2.4+i*5.6
        shape([(x, -12), (x+5.6, -12), (x+5.6, 1.0), (x, 6.4)], 4, brick, 3, .2, .45, glow=.05)
        box(x+1.2, x+4.6, -4.4, -.4, 3.4, '#ffe28a', .6, .1, .3, glow=.4)
    box(-13.4, -2.4, -12, -2, 3, '#d8702c', 3, .2, .45)
    for x in (-11, -7.4, -3.8):
        box(x-1.0, x+1.0, -8.6, -4.6, 2.4, '#5a2414', .6, .1, .2)
    box(-40, 40, -40, -11.6, 1, '#8a8478', 1, 0)


def homes():
    wall('#dfeef2', glow=.3)
    for i in range(3):
        x = -9.6+i*9.6
        tone = ('#b8727a', '#a8607a', '#c4848a')[i]
        shape([(x-4.7, -9), (x+4.7, -9), (x+4.7, 5.4), (x, 12.0), (x-4.7, 5.4)], 5, tone, 3, .2, .5, glow=.05)
        for z in (3.4, -3.4):
            box(x-2.0, x+2.0, z-1.9, z+1.7, 4.4, '#fff4c8' if z > 0 else '#5a3a50', .5, .1, .3, glow=.3)
    box(-40, 40, -40, -8.6, 3, '#3aa03c', 1, 0, glow=.12)
    for x in (-13, -5, 4.6, 12.6):
        blob((x, 0, -9.0), (3.4, 2, 2.7), '#2f8a34', line=.4)


def helmet():
    """A steel helmet left on the desk."""
    look(10)
    wall('#d8903c')
    halo(4, 6, 18, '#f2bc68', 15.9, .8)
    root = at(-.6, 0, -4.0, 1, (6, -14, 0))
    steel = k.foil((.05, '#27383e'), (.34, '#4c6a72'), (.60, '#7fa0a6'), (.86, '#c4dadc'), (.97, '#f4fcfc'))
    loft([(-.6, 0, 0, 13.6, 12.4), (.4, 0, 0, 13.2, 12), (2.0, -.4, 0, 10.4, 9.8), (7.0, -.6, 0, 9.4, 9), (11.0, -.8, 0, 6.4, 6.2), (12.6, -.8, 0, 2.4, 2.4)],
         steel, root, line=wide(.65))
    cord([(10.6*cos(2*pi*i/40)-.4, 10*sin(2*pi*i/40), 2.2) for i in range(40)], .7, ink('#2a3a3e', .5), root, closed=True, line=0)
    k.ball((-.8, 0, 13.0), (1.3, 1.3, 1.0), steel, root, line=wide(.4))


def invoice():
    wall('#6a4a28')
    halo(-4, 4, 18, '#94703e', 15.9, .8)
    leaf = at(-3.0, 2, -2.4, 1, (0, 26, 0))
    pts = [(-9.6, -12), (9.6, -12), (9.6, 10)]+[(9.6-i*2.4, 10+(1.6 if i % 2 else 0)) for i in range(1, 9)]
    shape(pts, 0, '#fbf4e0', .6, .1, .6, leaf, glow=.3)
    for i in range(5 if not o.small else 3):
        z = 6.4-i*(3.6 if not o.small else 5.4)
        box(-7, 2.4, z-.6, z+.5, -.5, '#a89878', .3, 0, 0, leaf)
        box(4.4, 7.4, z-.6, z+.5, -.5, '#c8503c', .3, 0, 0, leaf)
    brass = k.foil((.02, '#753c05'), (.30, '#b4691a'), (.52, '#f2a01c'), (.66, '#f6bc48'), (.90, '#fdeec0'))
    dollar((8.0, 7.6), 6.0, brass, line=.6, y=-6)


def regalia():
    """The mayor's chain of office."""
    wall('#7c1414')
    halo(0, 2, 18, '#b82a22', 15.9, .8)
    gold = k.foil(*BRASS)
    n = 18 if not o.small else 13
    for i in range(n+1):
        t = pi*(-.36+1.72*i/n)
        x, z = 10.4*cos(t), 4.2+8.6*sin(t)
        k.ball((x, 0, z), (1.55, 1.1, 1.55), gold, None, line=wide(.4))
    for s in (-1, 1):
        cord([(s*4.6, -.6, -3.6), (0, -1.0, -7.0)], 1.1, gold, None, line=wide(.4))
    round_plate(0, -9.4, 5.0, -2, gold, 1.8, .6, .6)
    round_plate(0, -9.4, 3.0, -2.6, '#2f5ca8', .8, .2, .3)


def handout():
    """A gift changes hands."""
    wall('#a8a8ac')
    halo(6, 12, 18, '#f6f0dc', 15.9, 1.)
    halo(4, -12, 16, '#b8b070', 15.8, .7)
    hand((-6.8, 0, -5.6), 4.6, (0, 14, 0), curl=(.22, .24, .26, .3), thumb=(58, .3), sleeve='#3a4a6c', reach=8)
    hand((8.0, -6, 6.4), 4.4, (0, 160, 0), curl=(.45, .48, .5, .55), thumb=(36, .5), sleeve='#8a8c92', reach=8, flip=-1)
    for x, y, z in ((-.6, -8, -.4), (1.6, -9, -2.6), (-2.4, -8, -2.8)):
        coin = at(x, y, z, 1, (0, 0, 0))
        round_plate(0, 0, 2.3, 0, '#f0b83c', .9, .3, .45, coin, rough=.25, metal=.3)


def notepad():
    wall('#1f8a36')
    for i in range(-4, 5):
        stroke([(-30, 15, i*6-14), (30, 15, i*6+14)], .5, '#2fae46')
        stroke([(-30, 14.8, i*6+14), (30, 14.8, i*6-14)], .5, '#16702a')
    leaf = at(2.0, 0, -1.4, 1, (0, 26, 0))
    box(-8.4, 8.4, 9.2, 14.4, -.4, '#4a5a88', 1.6, .5, .6, leaf)
    box(-8.0, 8.0, -13, 9.6, 0, '#f6efe0', .9, .3, .6, leaf, glow=.3)
    for i in range(6):
        cord([(-6.4+i*2.56, -.9, 8.4), (-6.4+i*2.56, -.9, 10.8)], .5, ink('#e4e8ec', .3, .3), leaf, line=wide(.15))
    for i in range(4 if not o.small else 3):
        z = 5.6-i*(3.8 if not o.small else 5)
        box(-6, 6-(i % 2)*3, z-.55, z+.45, -.5, '#a8a294', .3, 0, 0, leaf)
    pencil = at(-7.0, -5, 5.4, 1, (0, -38, 0))
    cord([(0, 0, -5.4), (0, 0, 9.4)], 1.25, ink('#d8281a', .35), pencil, line=wide(.5))
    loft([(-8.4, 0, 0, .1, .1), (-5.4, 0, 0, 1.2, 1.2)], ink('#f0d0a0', .6), pencil, line=wide(.4))


def shoppers():
    look(4)
    wall('#b08050')
    halo(0, 8, 16, '#e0b880', 15.9, .8)
    for s in (-1, 1):
        for i, tone in enumerate(('#8a4a2c', '#6e5a4c')):
            box(min(s*(16-i*4.6), s*(11.4-i*4.6)), max(s*(16-i*4.6), s*(11.4-i*4.6)), -20, 14-i*2.4, 8+i*3, tone, 1, .2, .35)
            for z in (9, 4.4):
                box(s*(13.6-i*4.6)-1.1, s*(13.6-i*4.6)+1.1, z-1.4-i, z+1.4-i, 7.4+i*3, '#f6dc94', .5, .1, .2, glow=.35)
    box(-40, 40, -40, -9.4, 14, '#d8ccb4', 1, 0)
    for x, y, z, s, coat, hat, turn in ((-8.4, 0, 1.4, 2.3, '#a8241c', ('#7c1c18', '#2c1010'), 40), (7.6, -1, 2.0, 2.4, '#a03048', ('#c84a5c', '#5a1a28'), -36),
                                        (0, 5, 3.0, 1.9, '#4a86c0', ('#3a6a9c', '#1c2c40'), 6), (13.4, 2, 5.4, 2.7, '#4a4a50', ('#33343a', '#17181c'), -70)):
        root = person((x, y, z), s, coat, hat=hat, turn=(4, 0, turn), eyes=False, line=.35)
        for t in (-1, 1):
            trouser(root, [(t*.8, 0, -5), (t*.95, 0, -8.6)], '#3a3030', 1.0, .75)
            arm(root, [(t*2.3, 0, -2.5), (t*3.0, -.2, -4.2), (t*2.6, -.7, -5.8)], coat, r=.8, tip=.6, fist=.5, line=.3)


# --- overlays --------------------------------------------------------------

def over_hood():
    person((5.2, 0, -1.4), 3.6, '#17181d', shirt='#fbf6ea', tie='#17181d', hat=('#17181d', '#0c0d10'), turn=(4, 0, 8), tilt=(4, 0, 0), eyes=False, line=.9)


def over_gun():
    k.INK = '#120d0c'
    root = revolver((-1.0, 0, -1.4), 1.72, (0, 0, 0), line=1.0)
    root.scale.x = -root.scale.x


def over_lens():
    k.INK = '#120d0c'
    brass = k.foil((.05, '#5a2410'), (.34, '#9a4a1c'), (.60, '#d8842c'), (.86, '#f8c878'), (.97, '#fff4d8'))
    cx, cz, r, n = -1.6, 3.6, 9.4, 56
    cord([(cx+r*cos(2*pi*i/n), 0, cz+r*sin(2*pi*i/n)) for i in range(n)], 1.35*o.unit**.4, brass, closed=True, line=wide(.6))
    cord([(cx+r*.74, 0, cz-r*.74), (cx+r*1.0, 0, cz-r*1.0)], 1.5, brass, line=wide(.6))
    cord([(cx+r*.96, 0, cz-r*.96), (cx+r*1.75, 0, cz-r*1.75)], 2.1, ink('#2a2428', .35), line=wide(.6))


def over_pay():
    dollar((0, 0), 11.6, ink('#e8201a', .4, glow=.25), line=1.0, bar=ink('#ff4a38', .4, glow=.25))


def _deep_gold():
    """For the bar of a sign with a white edge: a lighter one would run into it."""
    return k.foil((.02, '#6a3204'), (.30, '#94500e'), (.52, '#c8741a'), (.66, '#d88a26'), (.90, '#f2c05c'))


def over_cash():
    k.INK = '#fffaf0'
    dollar((0, 0), 8.4, line=1.05*o.unit**.3, bar=_deep_gold())


def over_lead():
    k.INK = '#fffaf0'
    dollar((9.0, 7.4), 5.6, line=.9*o.unit**.3, bar=_deep_gold())


def over_query():
    red = ink('#e8201a', .4, glow=.25)
    path = [Vector(p) for p in ((-6.0, 6.0), (-5.0, 10.0), (0, 12.4), (5.4, 10.4), (6.2, 6.0), (3.2, 2.0), (.4, -.6), (0, -4.4))]
    path = curve(path, 8)
    cast(path, [4.0]*len(path), -2, 3, .9, red, None, line=wide(1.0))
    k.ball((0, 0, -10.4), (2.7, 2.2, 2.7), red, None, line=wide(1.0))


# --- small keys ------------------------------------------------------------

def scales():
    crop(1.0)
    brass = k.foil((.05, '#3a2c10'), (.36, '#7a6428'), (.62, '#b89a48'), (.88, '#f0dc94'), (.97, '#fffbe0'))
    cord([(0, 0, -7), (0, 0, 8.4)], 1.2, brass, line=wide(.6))
    box(-5, 5, -9.4, -7, -1, brass, 2, .6, .6)
    cord([(-11, 0, 6.6), (11, 0, 6.6)], .95, brass, line=wide(.6))
    for s in (-1, 1):
        for d in (-3.4, 3.4):
            cord([(s*10.4, 0, 6.6), (s*10.4+d, 0, -2.0)], .4, brass, line=wide(.2))
        loft([(-4.6, s*10.4, 0, 1.4, 1.4), (-2.2, s*10.4, 0, 4.6, 3.6), (-1.6, s*10.4, 0, 4.6, 3.6)], brass, None, line=wide(.55))


def _flow(way):
    red = ink('#d0281a', .4, glow=.15)
    pts = [(-13.4, -2.8), (4.6, -2.8), (4.6, -7.0), (14.0, 0), (4.6, 7.0), (4.6, 2.8), (-13.4, 2.8)]
    plate([(way*x, z) for x, z in pts], 0, 2.4, red, None, .5, segments=1, line=wide(.7))
    dollar((-1.4*way, 0), 7.8, line=.8, y=-6)


def income():
    _flow(1)


def payment():
    _flow(-1)


def register():
    look(20)
    root = at(0, 0, -.6, .78, (0, 0, 26))
    wood, brass = ink('#c8742c', .4), ink('#f0b83c', .3, .3, glow=.1)
    box(-10, 10, -11, -5.4, -9, wood, 17, .6, .7, root)
    box(-9, 9, -5.4, 9.4, -2, '#d98a3c', 9, 1.2, .7, root)
    slope = at(0, -3.6, -.4, 1, (-42, 0, 0), root)
    box(-8.4, 8.4, -5.4, 5.4, -1.0, '#8a4a1c', 1.6, .3, .5, slope)
    for i in range(4 if not o.small else 3):
        for z in (-2.8, 1.0, 4.0) if not o.small else (-2, 2.6):
            k.ball((-5.8+i*(3.9 if not o.small else 5.8), -1.6, z), (1.3, .8, 1.2) if not o.small else (1.9, .9, 1.7), brass, slope, line=wide(.3))
    box(-6.4, 6.4, 5.4, 11.4, -1.4, '#fbf0c8', 2, .5, .6, root, glow=.25)
    box(-4.4, 4.4, -9.6, -7.0, -9.8, brass, 1, .4, .4, root)


def fedora():
    root = at(.4, 0, -4.4, 6.7, (13, 20, 14))
    k.fedora(root, ink('#7d7f80', .75), ink('#c8281a', .55, glow=.12), (0, 0, 0), -.75, wide(.6))


def daybook():
    """An open cash book with a loose slip on top."""
    look(8)
    wall('#2f62a8')
    halo(0, 12, 18, '#6aa0d0', 15.9, .8)
    root = at(0, 0, -.6, 1, (-14, 0, 0))
    box(-14.6, 14.6, -12.4, 11.6, 2.4, '#c8281a', 1.4, .5, .6, root)
    for s in (-1, 1):
        for j in range(2):
            leaf = at(0, 1.4-j*.8, 0, 1, (0, 0, s*(9-3*j)), root)
            box(min(0, s*13.8), max(0, s*13.8), -11.4, 10.8, 0, '#fbf4e2', .5, .2, .35, leaf, glow=.25)
        top = at(0, -.4, 0, 1, (0, 0, s*6), root)
        for i in range(4):
            box(min(s*2, s*12), max(s*2, s*12), 8-i*3.2-.4, 8-i*3.2+.3, -.4, '#c8a08c', .2, 0, 0, top)
    slip = at(0, -5, -5.4, 1, (-14, 45, 0))
    box(-8.4, 8.4, -8.4, 8.4, 0, '#fffaf0', .5, .1, .5, slip, glow=.35)
    for a, b in (((-8.4, 8.4), (8.4, 8.4)), ((-8.4, 8.4), (-8.4, -8.4))):
        stroke([(a[0], -.4, a[1]), (b[0], -.4, b[1])], .75*o.unit**.4, '#d8281a', slip, glow=.15)
    pen = at(1.4, -8, -4.4, 1, (0, 62, 0))
    cord([(0, 0, -6), (0, 0, 7)], .9, ink('#23304c', .3), pen, line=wide(.4))
    loft([(-8.4, 0, 0, .1, .1), (-6, 0, 0, .8, .8)], ink('#e8c868', .3, .3), pen, line=wide(.3))


def sack():
    k.boot(False)


def coin():
    """A bronze token with a plain dollar on it."""
    dark = k.foil((.02, '#1a160a'), (.30, '#4a3f1c'), (.55, '#857238'), (.80, '#c8b064'), (.96, '#f6e8b0'))
    disc = at(0, 0, 0, 1, (90, 0, 0))
    loft([(-2, 0, 0, 14.6, 14.6), (.6, 0, 0, 14.6, 14.6), (1.6, 0, 0, 13.6, 13.6), (1.2, 0, 0, 12.4, 12.4), (.8, 0, 0, 12.0, 12.0)], dark, disc, line=wide(.8))
    round_plate(0, 0, 12.0, -1.0, '#5e5228', .6, .1, 0, rough=.4, metal=.4)
    dollar((0, 0), 8.6, dark, line=.7, y=-3)


def dynamite():
    look(4)
    root = at(0, 0, .6, 1, (0, 38, 0))
    paper = ink('#d8b070', .7, glow=.08)
    for i, (y, z) in enumerate(((2, 5.4), (2, 0), (2, -5.4), (-2, 2.7), (-2, -2.7))):
        cord([(-10, y, z), (10, y, z)], 2.7, paper, root, line=wide(.5))
        for x in (-10.2, 10.2):
            k.ball((x, y, z), (.8, 2.3, 2.3), ink('#b88a4c', .7), root, line=wide(.3))
    for x in (-5.4, 5.4):
        box(x-1.1, x+1.1, -8.6, 8.6, -5.2, '#3a7a44', 1, .3, .35, root)
    round_plate(0, 0, 3.6, -7, '#e4e8ea', 1.6, .4, .5, root, glow=.2)
    round_plate(0, 0, 1.6, -7.6, '#d8281a', .8, .2, .2, root)
    stroke([(1, -7, 2.4), (4, -8, 7), (-2, -7, 10.6), (-7, -5, 8.6)], .6, '#2f5cb8', root, .3, soft=6)
    stroke([(-1, -7, -2.4), (-6, -8, -4), (-9.4, -5, -1)], .6, '#d8281a', root, .3, soft=6)


BUILDERS = {fn.__name__: fn for fn in (
    mayor, chief, fed, hood, faith, newsman, works, globe, judge, counsel, cop, house, doll, soup, refusal, jury, typewriter, gear, hearth, civic,
    portrait, land, boss, clerk, presskit, gazette, clock, grocer, witness, roadster, block, store, factory, homes, helmet, invoice, regalia, handout,
    notepad, shoppers, hood_cut, cop_cut, block_cut, over_hood, over_gun, over_lens, over_pay, over_cash, over_lead, over_query,
    scales, income, payment, register, fedora, daybook, sack, coin, dynamite)}
