# SPDX-License-Identifier: GPL-3.0-or-later
"""Scenes for the street, plan and rooftop toolbars, the popups, the message log and the prompts.

They print at twenty pixels and less, so each holds one object and few tones.
"""
from functools import partial
from math import cos, pi, sin

import key_models as k
from key_models import ball, cord, curve, fuse, ink, loft, plate
import order_models as o
from order_models import arm, at, blob, box, dim, halo, hand, look, person, shape, shoe, stroke, tommy, trouser, wall, wide
from scenes_boxes import dollar, round_plate, spike
from scenes_city import BRASS, STEEL, revolver, streets

SAND, RED = '#d8bf8a', '#e0281a'
GANG = {'red': '#e02a1c', 'green': '#1fb03a', 'blue': '#5a94dc', 'gold': '#f29a24'}


def _sand(light='#fff2c4'):
    wall(SAND)
    halo(-9, 9, 17, light, 15.9, .95)
    halo(12, -13, 16, '#8a6f42', 15.8, .75)


def _arrow(x, z, angle, size=1., colour=RED, y=-8, line=.7):
    """A stubby arrow whose tip is at x, z. Zero degrees points right."""
    root = at(x, y, z, size, (0, -angle, 0))
    plate([(0, 0), (-6.4, 6.0), (-6.4, 2.6), (-12, 2.6), (-12, -2.6), (-6.4, -2.6), (-6.4, -6.0)], -1, 2, ink(colour, .4, glow=.14), root, .6, segments=1,
          line=wide(line))


# --- toolbar ---------------------------------------------------------------

def halt():
    _sand()
    hand((0, -2, -2.6), 6.0, (0, -90, 0), curl=(.04,)*4, thumb=(52, .1), spread=7, cuff='#fbf6ea', sleeve='#4a4a52', line=.6)


def onward():
    """The hand drops: carry on."""
    _sand()
    hand((-2.4, -2, 1.8), 5.4, (0, 0, 0), curl=(0, .95, .95, .95), thumb=(66, .3), cuff='#fbf6ea', sleeve='#4a4a52', line=.6)
    _arrow(13.4, -9.4, 0, .9)


def query():
    _sand()
    gold = ink('#a87a18', .4, glow=.12)
    path = curve([(-6.6, 0, 6.0), (-5.0, 0, 10.6), (0, 0, 12.4), (5.4, 0, 10.0), (6.4, 0, 5.6), (3.4, 0, 2.0), (.4, 0, -1.0), (0, 0, -4.4)], 8)
    cord(path, 2.5, gold, None, line=wide(1.0))
    ball((0, 0, -10.8), (2.9, 2.4, 2.9), gold, None, line=wide(1.0))


def _glass():
    """The magnifier; whatever is modelled inside its ring lies further back."""
    wood = ink('#6a5a34', .4)
    cord([(6.0, -4, -5.4), (14.0, -5, -13.6)], 2.4, wood, None, line=wide(.7))
    steel = k.foil(*STEEL)
    cord([(-2.6+9.6*cos(2*pi*i/44), -4, 3.0+9.6*sin(2*pi*i/44)) for i in range(44)], 1.5, steel, None, closed=True, line=wide(.7))


def lens_plan():
    _sand()
    round_plate(-2.6, 3.0, 9.2, 4, '#fbf3dc', 1, .2, glow=.35)
    box(-5.2, 0, .4, 5.6, 2, '#d8321e', 1, .3, .5, glow=.15)
    _glass()


def lens_roof():
    _sand()
    round_plate(-2.6, 3.0, 9.2, 4, '#fbf3dc', 1, .2, glow=.35)
    box(-7.4, 2.2, -1.8, 7.8, 2, '#d8321e', 1, .3, .5, glow=.15)
    for x in (-5.0, -2.6, -.2):
        for z in (.6, 3.0, 5.4):
            box(x-.55, x+.55, z-.55, z+.55, 1.2, '#7a160e', .3, 0)
    _glass()


def _tower(root, w, h, brick, roof='#6a6a5c', rows=4):
    box(-w, w, -h, h, -w, brick, 2*w, .3, .6, root)
    top = at(0, 0, h, 1, (-90, 0, 0), root)
    box(-w*.86, w*.86, -w*.86, w*.86, -.4, roof, .6, .1, .2, top)
    for side in (0, 90):
        face = at(0, 0, 0, 1, (0, 0, side), root)
        for q in (-.5, 0, .5):
            for r in range(rows):
                z = -h+(r+.7)*2*h/(rows+.3)
                box(q*w*1.1-.16*w, q*w*1.1+.16*w, z-.5*h/rows, z+.5*h/rows, -w-.3, '#5a2c1c', .3, 0, 0, face)


def lens_block():
    _sand()
    round_plate(-2.6, 3.0, 9.2, 12, '#fbf3dc', 1, .2, glow=.35)
    _tower(at(-2.6, 4, 2.4, 1, (24, 0, 42)), 4.2, 4.6, '#d8502c', '#e8c8a0', 3)
    _glass()


def _hatted(z=-3.2, scale=4.0):
    root = person((0, 0, z), scale, '#8a6a2c', shirt='#f0e2c0', tie='#6a4a1c', hat=('#c89a34', '#6a4a1c'), eyes=False, turn=(6, 0, 0), line=.5, skin='#c88f60')
    return root


def round_up():
    """Keep these people in sight: arrows close on a man."""
    wall('#f2e2be', glow=.2)
    _hatted()
    for sx, sz in ((-1, 1), (1, 1), (-1, -1), (1, -1)):
        _arrow(sx*7.6, sz*7.2, {(-1, 1): -45, (1, 1): 225, (-1, -1): 45, (1, -1): 135}[sx, sz], .82, y=-9)


def let_go():
    wall('#a8a478')
    halo(0, 0, 16, '#d8cc98', 15.9, .8)
    _hatted()
    for sx, sz in ((-1, 1), (1, 1), (-1, -1), (1, -1)):
        _arrow(sx*14.4, sz*14.2, {(-1, 1): 135, (1, 1): 45, (-1, -1): 225, (1, -1): -45}[sx, sz], .82, '#fff6e4', y=-9)


def swap():
    """The view turns over: the far side comes to the front."""
    _sand('#fff6d8')
    jade = ink('#2fa8b4', .3, glow=.12)
    slab = at(0, 0, -.4, 1, (34, 0, 0))
    plate([(0, 9.4), (11.4, 0), (0, -9.4), (-11.4, 0)], -1.4, 2.8, jade, slab, .4, segments=1, line=wide(.8))
    shape([(0, 9.0), (10.6, .2), (0, .2), (-10.6, .2)], -1.8, '#7ad4d8', .3, 0, 0, slab, glow=.2)
    red = ink(RED, .4, glow=.14)
    for s in (1, -1):
        path = curve([(s*12.2, -5, s*3.4), (s*9.4, -5, s*9.4), (s*2.4, -5, s*11.6), (-s*2.0, -5, s*11.4)], 8)
        cord(path, 1.6, red if s > 0 else ink('#efe2c4', .5, glow=.15), None, line=wide(.6))
        root = at(-s*1.6, -5, s*11.4, 1, (0, 0 if s < 0 else 180, 0))
        plate([(5.0, 0), (-1.2, 4.0), (-1.2, -4.0)], -1.4, 2.4, red if s > 0 else ink('#efe2c4', .5, glow=.15), root, .4, segments=1, line=wide(.6))


def hollow():
    """Take the buildings off the street."""
    _sand()
    _tower(at(0, 0, -4.4, 1, (26, 0, 42)), 6.2, 5.4, '#d8643a', '#5a6a54', 3)
    _arrow(0, 2.6, -90, 1.0, y=-14)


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
    _tower(at(0, -4, -.6, 1, (26, 0, 42)), 5.6, 7.0, '#d0683c', '#7a7a68', 4)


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
    hand((0, -2, -2.4), 5.2, (0, -90, 0), curl=(.04,)*4, thumb=(52, .1), spread=4, cuff='#fbf6ea', sleeve='#4a4a52', line=.55)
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

def automatic(where=(0, 0, 0), scale=1., turn=(0, -28, 0)):
    """The boss's own: muzzle at the upper right."""
    root = at(*where, scale, turn)
    steel, grip = k.foil(*STEEL), ink('#6a4022', .5)
    box(-9.4, 11.4, 1.0, 5.4, -1.2, steel, 2.4, .6, .8, root)
    box(-9.0, 9.4, -.6, 1.2, -1, '#4a525a', 2.0, .2, .6, root)
    plate([(-8.8, -.4), (-3.2, -.4), (-5.4, -11.4), (-11.6, -11.0)], -1.4, 2.8, grip, root, .6, line=wide(.8))
    cord(curve([(-3.4, 0, -.6), (-2.8, 0, -4.2), (.8, 0, -4.0), (1.0, 0, -.6)], 6), .65, ink('#4a525a', .4), root, line=wide(.5))
    return root


def sidearm():
    _sand('#ffd878')
    automatic((.6, -1, .4), 1.05)


def copcap():
    """Gangsters and police: the peaked cap."""
    _sand()
    cloth, peak = ink('#23305c', .6, glow=.1), ink('#121318', .2)
    loft([(-3.4, 0, 1, 8.0, 7.0), (.4, 0, 1, 8.6, 7.6), (4.0, 0, 1, 12.4, 10.4), (7.0, 0, 1.4, 12.8, 10.8), (9.4, 0, 2, 9.8, 8.4), (10.4, 0, 2, 5, 4)], cloth, None,
         line=wide(.8))
    ball((0, -7.0, -5.0), (9.6, 5.4, 2.5), peak, None, line=wide(.8))
    cord(curve([(-7.8, -5, -2.4), (0, -8.4, -3.4), (7.8, -5, -2.4)], 8), .6, k.foil(*BRASS), None, line=wide(.3))
    spike(0, 4.4, 5, 4.4, 2.0, -10, '#f6c43c', pi/2, .7, .25)


def exclaim():
    _sand()
    black = ink('#1a1a20', .3)
    loft([(-3.4, 0, 0, 1.6, 1.5), (3.4, 0, 0, 2.9, 2.6), (10.4, 0, 0, 3.7, 3.3), (12.6, 0, 0, 2.6, 2.3)], black, None, line=wide(.4))
    ball((0, 0, -9.0), (3.1, 2.7, 3.1), black, None, line=wide(.4))


def tally():
    """Waiting: a held-up hand, and the days scratched on the wall."""
    _sand()
    for x in (6.0, 9.0, 12.0):
        stroke([(x, 10, -5), (x, 10, 11)], .75, '#7a4a1c')
    stroke([(3.6, 9, -1.4), (14.4, 9, 7.4)], .75, '#7a4a1c')
    hand((-4.4, -2, -3.4), 5.2, (0, -90, 0), curl=(.04,)*4, thumb=(48, .1), spread=5, cuff='#fbf6ea', sleeve='#4a4a52', line=.55)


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
    wall('#cdb688')
    round_plate(0, 0, 14.0, 6, '#fff8e8', 1, .3, .6, glow=.2)
    round_plate(0, 0, 12.6, 5, GANG[colour], 1, .3, glow=.2)
    halo(-5, 6, 9, '#ffffff', 4.8, .45)
    revolver((-.4, -2, .4), 1.72, (0, 0, 0), line=.7).scale.x = -1.72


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
    _sand()
    root = at(1.4, 0, 0, 1)
    tan, lit = ink('#c88444', .6, glow=.2), ink('#dc9c58', .6, glow=.22)
    fuse([ball((-1.0, 0, -way*2.0), (5.6, 4, 5.0), tan, line=0), cord([(0, 0, -way*2.0), (6, 0, -way*2.0)], 4.0, tan, line=0)], .3, tan, root, line=wide(.7), soften=8)
    for i in range(4):
        z = -way*(2.4+(i-1.5)*2.5)
        stroke([(-1.4, -4.4, z), (-6.4, -4.6, z), (-6.8, -2.6, z)], 1.45, lit, root, line=.5, soft=5)
    cord(curve([(1.4, -1, way*1.0), (-.8, -1.6, way*5.4), (-1.4, -1.6, way*11.6)], 8), lambda t: 2.5-.5*t, lit, root, line=wide(.7))
    loft([(5.4, -way*2.0, 0, 4.4, 4.6), (7.6, -way*2.0, 0, 4.6, 4.8)], ink('#fffaf0', .7, glow=.25), root, axis='x', line=wide(.5))
    loft([(7.6, -way*2.0, 0, 5.0, 5.2), (20, -way*2.0, 0, 5.8, 6)], ink('#2f62d0', .7, glow=.15), root, axis='x', line=wide(.6))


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
    dollar((0, 0), 13.4, ink('#157060', .35, glow=.12), width=1.25, line=1.0)


def every():
    _sand()
    dollar((0, 0), 13.4, width=1.25, line=1.0)


def owned():
    _sand()
    dollar((-4.8, 2.4), 11.0, width=1.5, line=.9, y=2)
    person((6.0, -4, -5.0), 3.3, '#1c1c22', shirt='#fbf6ea', tie='#1c1c22', hat=('#1c1c22', '#5a5a62'), eyes=False, turn=(4, 0, -8), line=.5)


def racket():
    """Paying for protection."""
    _sand()
    dollar((2.8, 2.6), 11.0, width=1.5, line=.9, y=2)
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
    dollar((0, 0), 13.0, width=1.25, line=1.1)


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
    halt, onward, query, lens_plan, lens_roof, lens_block, round_up, let_go, swap, hollow, focus, switch_view, revoke, hold, alight, fire, brawl, tail, stroll,
    bolt, nix, sidearm, copcap, exclaim, tally, envelope, iris, wastebasket, hats, papers, letter, letter_out, again, joined, parted, cease, takings, repair,
    boarded, sellout, every, owned, racket, kick, homeward, wage, arcade, barrel, banknote, amphora)}
BUILDERS.update({f'filter_{c}': partial(filter_, c) for c in GANG})
BUILDERS.update({'thumb_up': partial(thumb, 1), 'thumb_down': partial(thumb, -1)})
BUILDERS.update({'log_first': partial(_step, -1, True), 'log_back': partial(_step, -1, False), 'log_next': partial(_step, 1, False), 'log_last': partial(_step, 1, True)})
