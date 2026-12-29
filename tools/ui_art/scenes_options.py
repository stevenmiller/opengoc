# SPDX-License-Identifier: GPL-3.0-or-later
"""Larger pictures: the Options page, its switches and two banner cards.

The frame is not square. Each scene fills the longer side with thirty units and keeps its
subject inside the shorter one.
"""
from math import cos, pi, radians, sin
from pathlib import Path
import sys

from mathutils import Vector

import key_models as k
from key_models import ball, cord, curve, ink, loft, mesh, plate
from order_models import at, blob, box, dim, halo, lamp, look, note, shape, stroke, wall
from scenes_boxes import round_plate, spike

sys.path.append(str(Path(__file__).resolve().parents[1]/'blender'))
import pistol

SILVER = ((.03, '#1c2026'), (.34, '#59626c'), (.60, '#a2adb6'), (.85, '#eaf0f2'), (.97, '#ffffff'))


# --- save and load ---------------------------------------------------------

def _pistol(where, scale, turn):
    """The army pistol of the desks, in darker blued steel, with its own light along the slide."""
    root = pistol.build(blue=('505b68', '697583'))
    root.location, root.scale, root.rotation_euler.y = where, (scale,)*3, radians(turn)
    k.outline(pistol.contour(root), .22)
    return root


def _strongbox(way):
    """An open cash box seen from above. The arrow says whether the money goes in or out."""
    wall('#17241e')
    halo(0, 0, 17, '#2f4a3c', 15.9, .9)
    for x in (-6.6, 6.6):
        box(x-.9, x+.9, -17, 17, 6, '#5a3a22', 8, .3, .3)
    for z in (-15.6, 15.6):
        box(-8, 8, z-.9, z+.9, 5.8, '#5a3a22', 8, .3, .3)
    for row in range(4):
        for col in range(2):
            x, z = -2.7+col*5.4, -12.6+row*2.75
            stack = at(x, 6-row*.1, z, 1, (0, (col*2-1)*(2 if row % 2 else -2), 0))
            box(-2.35, 2.35, -1.1, 1.1, .4, '#a9b392', 1.4, .1, .25, stack)
            note((0, .3, 0), .96, (0, 0, 0), stack, line=0)
            box(-.42, .42, -1.14, 1.14, .1, '#e8dcb8', .3, .05, .12, stack, glow=.15)
    _pistol((.9, 3.4, 8.2), .052, -112)
    lamp((-9, -10, 17), 2400, '#fff0d8', 1.2)
    # Oxblood lacquer, near the book's own cover: the owner found the signal red too loud here (2026-12-28).
    red = ink('#7c2219', .6, glow=.7)
    pts = [(-1.75, -7.6), (1.75, -7.6), (1.75, 1.6), (4.5, 1.6), (0, 7.4), (-4.5, 1.6), (-1.75, 1.6)]
    tilt = at(0, -6, -.4, 1, (-14*way, 0, 0))
    plate([(x, way*z) for x, z in pts], -1, 2.2, red, tilt, .5, segments=2, line=.45)


def deposit():
    _strongbox(1)


def withdraw():
    _strongbox(-1)


# --- the harbour views -----------------------------------------------------

def _harbour(sky=True):
    wall('#a8ccd4', glow=.35)
    halo(0, 10, 24, '#dcecee', 15.9, .9)
    for x, w, h, tone in ((-14.4, 3.4, -.6, '#2f5a60'), (-11.4, 3, 1.8, '#26484e'), (-8.2, 3.2, .2, '#3a6a6e'), (-5.0, 2.6, 3.0, '#2f5a60'), (-2.4, 2.8, .8, '#26484e'),
                          (.6, 3.0, 2.2, '#3a6a6e'), (3.8, 3.0, .4, '#2f5a60'), (6.8, 2.8, 3.4, '#26484e'), (9.8, 3.0, 1.0, '#3a6a6e'), (13.0, 3.4, 2.4, '#2f5a60')):
        box(x-w/2, x+w/2, -9, h, 11, tone, 2, .1, .12)
        for z in range(-6, int(h), 2):
            for dx in (-.7, .7):
                box(x+dx-.3, x+dx+.3, z, z+.8, 10.7, '#d8e4b0', .3, 0, glow=.3)
    box(-40, 40, -40, -7.6, 9, '#4a86a0', 1, 0)
    for i, (x, z, w) in enumerate(((-11, -9.4, 2.4), (-3, -10.2, 3.0), (6, -9.2, 2.6), (12, -11.0, 2.2), (-8, -12.4, 3.2), (1.6, -13.4, 2.6), (9, -14.0, 3.0))):
        blob((x, 8.6, z), (w, .3, .26), '#b8dce4', glow=.4)


def watch():
    """Back to the start of this city: time over the skyline."""
    _harbour()
    gold = k.foil((.05, '#5e3e12'), (.34, '#a87428'), (.58, '#dca840'), (.84, '#f8e09a'), (.97, '#fffbe6'))
    x, z, r = 0, 3.6, 8.6
    cord([(x+1.5*cos(2*pi*i/24), 3, z+r+2.4+1.5*sin(2*pi*i/24)) for i in range(24)], .42, gold, closed=True, line=.25)
    box(x-.8, x+.8, z+r-.4, z+r+1.3, 3, gold, 1.4, .2, .25)
    cord([(x+r*cos(2*pi*i/60), 3, z+r*sin(2*pi*i/60)) for i in range(60)], .85, gold, closed=True, line=.35)
    round_plate(x, z, r-.4, 3, '#fbf8ee', 1, .1, 0, glow=.3)
    for i in range(12):
        a = pi*i/6
        big = i % 3 == 0
        cord([(x+(r-1.0)*cos(a), 2.6, z+(r-1.0)*sin(a)), (x+(r-(2.3 if big else 1.7))*cos(a), 2.6, z+(r-(2.3 if big else 1.7))*sin(a))], .28 if big else .16,
             ink('#22242c'), None, line=0)
    for a, l, w in ((pi*.5+.95, 4.0, .38), (pi*.5-.25, 5.8, .28)):
        cord([(x-.8*cos(a), 2.2, z-.8*sin(a)), (x+l*cos(a), 2.2, z+l*sin(a))], w, ink('#22242c'), None, line=0)
    blob((x, 2, z), .55, '#d8281a')
    # the near bank and its towers cover the lower rim
    for bx, w, h in ((-13.6, 3.4, -2.4), (-10.2, 3, -.4), (-6.6, 3.6, -3.4), (-2.6, 3.4, -4.4), (1.6, 3.4, -3.0), (5.6, 3.2, -4.8), (9.2, 3.2, -1.4), (13.0, 3.6, -3.2)):
        box(bx-w/2, bx+w/2, -9, h, -2, '#1f3a40', 2, .1, .15)
        for wz in range(-7, int(h)-1, 2):
            box(bx-.9, bx-.3, wz, wz+.8, -2.3, '#f0dc94', .3, 0, glow=.4)
            box(bx+.4, bx+1.0, wz, wz+.8, -2.3, '#f0dc94', .3, 0, glow=.4)


def suitcase():
    """Off to another city."""
    _harbour()
    khaki, shade = '#c8b078', '#b09860'
    stroke([(12.4, 0, 20), (12.0, 0, 6), (11.4, -.6, -11)], 3.3, shade, line=.4, soft=8)
    stroke([(7.6, -3, 20), (7.8, -3, 6), (7.4, -3.4, -10.6)], 3.4, khaki, line=.4, soft=8)
    for x, y in ((11.6, -1.4), (7.0, -4.4)):
        ball((x-.8, y, -13.0), (3.2, 2.0, 1.5), ink('#3a2418', .3), None, line=.4)
    case = at(1.2, -7, -7.8, 1, (0, 0, -8))
    leather, trim, brass = ink('#8a2a24', .4), ink('#5c1a16', .45), ink('#e0b04c', .3, .3)
    box(-7.0, 7.0, -5.6, 4.4, -1.6, leather, 3.4, .7, .5, case)
    for x in (-4.4, 4.4):
        box(x-.75, x+.75, -5.8, 4.6, -1.9, trim, 4, .2, .25, case)
        box(x-.55, x+.55, 1.0, 2.4, -2.3, brass, .5, .1, .2, case)
    for sx in (-1, 1):
        for z in (-5.2, 3.9):
            ball((sx*6.6, -1.4, z), (.9, .7, .8), brass, case, line=.2)
    cord(curve([(-2.0, 0, 4.4), (-1.7, 0, 6.2), (1.7, 0, 6.2), (2.0, 0, 4.4)], 8), .5, trim, case, line=.3)
    sleeve = curve([(6.4, -7, 17), (5.0, -7.6, 8), (2.2, -7.6, .4)], 10)
    cord(sleeve, lambda t: 2.3-.6*t, ink('#a88c54', .8, glow=.08), None, line=.4)
    ball((1.5, -7.6, -1.4), (1.6, 1.3, 1.5), ink('#e2ab78', .7, glow=.25), None, line=.35)


def liner():
    """A liner's bow comes in past the skyline."""
    _harbour()
    navy = ink('#2c3c6a', .4)
    bow = [(-24, 13.4), (-3.6, 14.6), (-5.4, 4), (-7.4, -9.6), (-24, -9.6)]
    plate(bow, 0, 7, navy, None, .9, line=.5)
    shape([(-24, 10.4), (-4.3, 11.4), (-4.6, 9.8), (-24, 8.8)], -.5, '#f4efe0', .6, .1, .2, glow=.2)
    shape([(-24, -6.6), (-6.8, -6.6), (-7.4, -9.8), (-24, -9.8)], -.5, '#b8301e', .6, .1, .25, glow=.1)
    for i in range(3):
        round_plate(-14.4+i*3.4, 5.4, .8, -.8, '#f6e2a0', .5, .1, .3, glow=.4)
    anchor = at(-9.4, -1, .4, .9)
    steel = ink('#c8ced2', .3, .2)
    cord([(0, 0, 2.4), (0, 0, -2.0)], .38, steel, anchor, line=.25)
    cord(curve([(-1.9, 0, -.6), (-1.2, 0, -2.0), (0, 0, -2.4), (1.2, 0, -2.0), (1.9, 0, -.6)], 6), .38, steel, anchor, line=.25)
    cord([(-1.1, 0, 1.4), (1.1, 0, 1.4)], .3, steel, anchor, line=.2)
    for x, w in ((-11, 6.4), (-5.4, 3.4), (-1.6, 2.2)):
        blob((x, -2, -10.0), (w, 1, 1.1), '#f4fafa', glow=.5)
    cord([(-6.0, 1, 14.6), (3.0, 1, 21)], .16, ink('#2a2a30'), None, line=0)


# --- music and quit --------------------------------------------------------

def piano():
    look(18)
    wall('#5a2416', y=30)
    root = at(1.0, 0, -.6, 1, (0, 0, 16))
    box(-26, 26, 2.2, 12, 4, '#6e2c1a', 8, .3, .3, root)
    for i in range(9):
        cord([(-26, 3.9, 3.0+i*.6), (26, 3.9, 3.0+i*.6+.2)], .06, ink('#4a1c10'), root, line=0)
    ivory, ebony = ink('#fbf8ee', .22, glow=.15), ink('#141418', .16)
    flat = at(0, 0, 0, 1, (-90, 0, 0), root)
    pattern = (1, 1, 0, 1, 1, 1, 0)
    for i in range(-9, 10):
        x = i*2.25
        plate([(x-1.08, -9), (x+1.08, -9), (x+1.08, 4), (x-1.08, 4)], 1.0, 1.4, ivory, flat, .16, line=.16)
        if pattern[i % 7]:
            plate([(x+.52, -3.4), (x+1.74, -3.4), (x+1.74, 4), (x+.52, 4)], -.2, 2.0, ebony, flat, .22, line=.16)


def ticket():
    """Admit one, on the way out."""
    wall('#8a4a24')
    for i in range(-4, 5):
        stroke([(-30, 15, i*2.4-1.2), (0, 15, i*2.4+.4), (30, 15, i*2.4-.4)], .12, '#6a3416', soft=6)
    root = at(0, 2, 0, 1, (0, 3, 0))
    teeth = []
    n = 8
    for i in range(n+1):
        teeth.append((12.6+(.8 if i % 2 else 0), 3.5-7.0*i/n))
    for i in range(n+1):
        teeth.append((-12.6-(.8 if i % 2 else 0), -3.5+7.0*i/n))
    shape(teeth, 0, '#3f78c0', .5, .1, .35, root, glow=.12)
    shape([(x*.955, z*.86) for x, z in teeth], -.2, '#5a94d8', .4, 0, 0, root, glow=.15)
    dark = ink('#17366e', .8)
    for i in range(7):
        cord([(4.4, -.5, -2.8+i*.95), (4.4, -.5, -2.35+i*.95)], .14, dark, root, line=0)
    for r in (2.5, 1.9):
        cord([(-6.4+1.5*r*cos(2*pi*i/40), -.5, .1+r*sin(2*pi*i/40)) for i in range(40)], .15, dark, root, closed=True, line=0)
    for i in range(4):
        z = 1.6-i*1.05
        cord(curve([(-2.4+j*.8, -.5, z+(.28 if j % 2 else -.28)) for j in range(8)], 6), .15, dark, root, line=0)
    spike(8.5, 1.0, 5, 1.7, .7, 1.4, '#17366e', pi/2, glow=.3)
    for z, w in ((-1.3, 2.7), (-2.3, 2.0)):
        box(8.5-w, 8.5+w, z-.26, z+.26, -.6, dark, .3, 0, 0, root)
    # the way to go
    plate([(-9.2, -.32), (-5.2, -.32), (-5.2, -1.0), (-3.6, .1), (-5.2, 1.2), (-5.2, .52), (-9.2, .52)], -.7, .4, ink('#fff8e8', .6, glow=.3), root, .06, line=.18)


def records():
    wall('#6e2a1a')
    halo(6, 2, 16, '#a8442a', 15.9, .8)
    page = at(-9.4, 3, .2, 1, (0, -9, 0))
    box(-4.8, 4.8, -5, 5, 0, '#fbf4e0', .4, .1, .3, page, glow=.25)
    for g in range(3):
        for i in range(5):
            z = 3.4-g*2.6-i*.34
            box(-4.2, 4.2, z-.05, z+.05, -.4, '#8a8478', .2, 0, 0, page)
        for i in range(6):
            x, z = -3.6+i*1.4, 2.8-g*2.6+((i*3+g) % 4)*.3
            ball((x, -.5, z), (.34, .2, .26), ink('#1c1c22'), page, line=0)
            cord([(x+.3, -.5, z), (x+.3, -.5, z+1.0)], .07, ink('#1c1c22'), page, line=0)
    for j, (x, tone) in enumerate(((-2.4, '#2f7a44'), (4.0, '#c8a03c'), (10.4, '#d8401e'))):
        y = 1-j*1.4
        disc = at(x, y, -.8, 1, (90, 0, 0))
        loft([(-.2, 0, 0, 5.0, 5.0), (.2, 0, 0, 5.0, 5.0)], ink('#141418', .2), disc, line=.28)
        for r in (4.5, 3.9, 3.3, 2.7):
            cord([(x+r*cos(2*pi*i/56), y-.24, -.8+r*sin(2*pi*i/56)) for i in range(56)], .05, ink('#5a5a62', .2), None, closed=True, line=0)
        for a in (.9, 4.04):
            shape([(x+q*cos(b), -.8+q*sin(b)) for q, b in ((2.2, a-.12), (4.8, a-.16), (4.8, a+.16), (2.2, a+.12))], y-.32, '#8a8c94', .1, 0, glow=.25)
        round_plate(x, -.8, 1.75, y-.5, tone, .3, .05, .16, glow=.12)
        round_plate(x, -.8, .3, y-.8, '#141418', .3, 0)


# --- hall of fame ----------------------------------------------------------

def _round_label(x, y, radius, reach, low, high, mat, lift=.03):
    """Paper pasted round a bottle. `low` and `high` give its edges at -1..1 across it."""
    rows, cols, points = 14, 41, []
    for j in range(rows):
        for i in range(cols):
            u = 2*i/(cols-1)-1
            z = low(u)+(high(u)-low(u))*j/(rows-1)
            t = radians(reach)*u
            points.append((x+(radius+lift)*sin(t), y-(radius+lift)*cos(t), z))
    return mesh(points, [(j*cols+i, j*cols+i+1, (j+1)*cols+i+1, (j+1)*cols+i) for j in range(rows-1) for i in range(cols-1)], mat, None, smooth=True, line=0)


def _champagne(x, y, foot):
    """Heavy green glass with long sloping shoulders, a wired cork under gold foil, and a scrolled label."""
    glass = ink('#16402c', .08)
    glass.node_tree.nodes['Principled BSDF'].inputs['Coat Weight'].default_value = .6
    r = 3.25
    profile = ((0, r*.92), (.5, r), (8.2, r), (9.8, r*.96), (11.4, r*.82), (13.2, r*.60), (15.0, r*.44), (17.0, r*.36), (19.4, r*.335))
    loft([(foot+z, x, y, w, w) for z, w in profile], glass, None, n=64, line=.4)
    gold = k.foil((.05, '#5a3a10'), (.32, '#a87426'), (.56, '#d8a63e'), (.82, '#f6dc94'), (.97, '#fffbe4'))
    # The foil comes down the neck in folds. A collar marks the lip, and the cork domes above it.
    n, points = 72, []
    skirt = ((14.0, .53), (15.0, .475), (17.0, .395), (19.2, .37), (19.8, .37), (20.0, .45), (20.6, .45), (20.8, .37), (21.4, .40), (22.2, .40), (22.8, .27), (22.95, .02))
    for j, (z, w) in enumerate(skirt):
        for i in range(n):
            t = 2*pi*i/n
            fold = 1+.018*sin(18*t)*(1 if j < 5 else .4)
            points.append((x+r*w*fold*cos(t), y+r*w*fold*sin(t), foot+z-(.55*cos(6*t) if j == 0 else 0)))
    mesh(points, [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(len(skirt)-1) for i in range(n)], gold, None, smooth=True, line=.3)
    # A shield with a scrolled top: gold edge, cream paper, a red seal and lines of small type.
    top = lambda u: foot+7.0+.9*cos(pi*u)*(abs(u) < .5)+.9*max(0, abs(u)-.72)
    low = lambda u: foot+1.7+.35*u*u
    _round_label(x, y, r, 64, low, top, gold, .04)
    _round_label(x, y, r, 58, lambda u: low(u)+.38, lambda u: top(u)-.38, ink('#f1e6c8', .8, glow=.12), .08)
    red, type_ = ink('#9c2018', .5), ink('#4a3a2a', .8)
    _round_label(x, y, r, 13, lambda u: foot+5.5-1.05*(1-u*u)**.5, lambda u: foot+5.5+1.05*(1-u*u)**.5, red, .12)
    for z, reach, h in ((4.0, 42, .30), (3.25, 30, .16), (2.75, 36, .16)):
        _round_label(x, y, r, reach, lambda u, z=z: foot+z-h/2, lambda u, z=z: foot+z+h/2, type_, .12)


def goblet():
    dim(.8, .6, .8)
    wall('#0f0d10')
    halo(-3, 4, 16, '#4a3a34', 15.9, .9)
    halo(8, -6, 12, '#5a2c1c', 15.8, .7)
    silver = k.foil(*SILVER)
    x = -2.9
    loft([(-13.4, x, 0, 4.6, 4.2), (-12.4, x, 0, 4.6, 4.2), (-11.2, x, 0, 2.6, 2.4), (-9.6, x, 0, 1.1, 1.0), (-6.4, x, 0, .95, .9), (-5.4, x, 0, 1.7, 1.6), (-4.6, x, 0, 1.2, 1.1),
          (-3.0, x, 0, 3.0, 2.8), (.6, x, 0, 5.4, 5.0), (5.4, x, 0, 6.2, 5.8), (9.4, x, 0, 6.4, 6.0), (11.0, x, 0, 7.0, 6.6), (11.8, x, 0, 7.0, 6.6), (10.4, x, 0, 6.2, 5.8)],
         silver, None, line=.45)
    for z, r in ((8.0, 6.45), (2.6, 5.95)):
        cord([(x+r*cos(2*pi*i/60), r*.93*sin(2*pi*i/60), z) for i in range(60)], .26, silver, None, closed=True, line=.15)
    for q in (-1, 1):
        cord(curve([(x+q*6.0, 0, 8.8), (x+q*8.6, 0, 9.2), (x+q*9.0, 0, 5.4), (x+q*6.8, 0, 2.4), (x+q*4.6, 0, .4)], 8), .62, silver, None, line=.35)
    _champagne(6.3, -7, -13.9)
    box(-30, 30, -40, -13.2, -4, '#3a1c12', 20, .3, .3)


# --- small pictures --------------------------------------------------------

def cityview():
    look(38)
    wall('#4a4844', y=40)
    root = at(0, 0, -1.5, 1, (0, 0, 45))
    plane = at(0, 0, 0, 1, (-90, 0, 0), root)
    box(-40, 40, -40, 40, 0, '#77726a', .5, 0, 0, plane)
    tones = ('#b0633a', '#c9b48c', '#8a5a44', '#a8a298', '#7a4a34', '#cf9a54')
    for i in range(-3, 4):
        for j in range(-3, 4):
            x, y, h = i*7.4, j*7.4, 2.4+((i*5+j*3) % 4)*1.4
            block = at(x, y, 0, 1, (0, 0, 0), root)
            tone = tones[(i*2+j*5) % 6]
            box(-2.6, 2.6, 0, h, -2.6, tone, 5.2, .15, .25, block)
            roof = at(0, 0, h+.02, 1, (-90, 0, 0), block)
            box(-2.2, 2.2, -2.2, 2.2, -.2, '#5c5650' if (i+j) % 2 else '#8c8478', .3, .1, .15, roof)
            for side in (0, 90):
                face = at(0, 0, 0, 1, (0, 0, side), block)
                for q in (-1.4, 0, 1.4):
                    for z in range(1, int(h)):
                        box(q-.35, q+.35, z, z+.55, -2.75, '#f0d890' if (i+j+z) % 3 == 0 else '#2c2824', .2, 0, 0, face, glow=.2)


def pages():
    """The week's papers laid open."""
    wall('#7a4a2c')
    root = at(0, 0, 0, 1, (0, 0, 0))
    box(-13.8, 13.8, -10.2, 10.0, 3, '#6e1a16', 1, .4, .4, root)
    for s in (-1, 1):
        leaf = at(0, 1, 0, 1, (0, 0, s*5), root)
        box(min(0, s*13.0), max(0, s*13.0), -9.4, 9.2, 0, '#fbf4e2', .6, .2, .3, leaf, glow=.28)
        for i in range(3):
            z = 6.4-i*5.4
            x = s*3.4
            box(x-2.0, x+2.0, z-1.9, z+1.7, -.5, ('#5a86b0', '#c8542c', '#4a8a54', '#d8a23c')[(i+(s > 0)) % 4], .3, .1, .2, leaf, glow=.15)
            ball((x, -.8, z+.4), (.75, .2, .85), ink('#e2ab78', .7, glow=.25), leaf, line=0)
            box(x-1.3, x+1.3, z-1.9, z-.6, -.8, '#23262e', .2, .05, 0, leaf)
            for q in range(3):
                box(min(s*6.4, s*(11.6-q)), max(s*6.4, s*(11.6-q)), z+1.0-q*1.3-.28, z+1.0-q*1.3+.28, -.5, '#a08c78', .3, 0, 0, leaf)
    for z in (-6, 0, 6):
        cord([(1.2*cos(2*pi*i/20), -.6+.8*sin(2*pi*i/20), z) for i in range(20)], .32, ink('#d8b04c', .3, .3), closed=True, line=.2)


def bang():
    wall('#f0e6c8', glow=.15)
    halo(0, 0, 20, '#fff8e0', 15.9, .8)
    spike(0, 0, 11, 14.6, 8.4, 2, '#d8241a', .1, .6, .3)
    spike(0, 0, 11, 11.6, 6.6, 0, '#f08a1c', .24, .3, .6)
    spike(0, 0, 11, 9.0, 5.2, -2, '#fbdc4c', .1, .2, .9)
    dark = ink('#c81e14', .4, glow=.2)
    loft([(-1.6, 0, -4, .95, .9), (2.0, 0, -4, 1.5, 1.4), (5.0, 0, -4, 1.9, 1.7), (6.2, 0, -4, 1.4, 1.3)], dark, None, line=.5)
    ball((0, -4, -4.4), (1.6, 1.4, 1.6), dark, None, line=.5)


def tune():
    wall('#f0e6c8', glow=.15)
    halo(-4, 6, 18, '#fffaf0', 15.9, .8)
    black = ink('#17171d', .3)
    for x, z in ((-6.4, -7.4), (6.4, -5.0)):
        head = at(x, 0, z, 1, (0, -22, 0))
        ball((0, 0, 0), (4.0, 2.4, 2.9), black, head, line=.5)
        cord([(x+3.2, 0, z+.6), (x+3.2, 0, z+16.0)], .85, black, None, line=.4)
    plate([(-4.0, 8.4), (10.4, 10.8), (10.4, 6.6), (-4.0, 4.2)], -.8, 1.8, black, None, .3, line=.4)


def play():
    wall('#ece2c4', glow=.15)
    halo(-4, 6, 18, '#fffaf0', 15.9, .8)
    plate([(-7.4, -9.4), (-7.4, 9.4), (10.4, 0)], -2, 2.6, ink('#d8241a', .36, glow=.15), None, .9, line=.8)


def stop():
    wall('#ece2c4', glow=.15)
    halo(-4, 6, 18, '#fffaf0', 15.9, .8)
    plate([(-8.4, -8.4), (8.4, -8.4), (8.4, 8.4), (-8.4, 8.4)], -2, 2.6, ink('#d8241a', .36, glow=.15), None, .9, line=.8)


def signature():
    """Signed and stamped."""
    wall('#e4dcae', glow=.2)
    for i in range(-3, 4):
        box(-30, 30, i*1.9-.05, i*1.9+.05, 15.6, '#c8c094', .3, 0)
    blue = ink('#2f4ab0', .8, glow=.15)
    for r in (3.9, 3.0):
        cord([(3.4+r*cos(2*pi*i/48), 10, .2+r*sin(2*pi*i/48)) for i in range(48)], .2, blue, None, closed=True, line=0)
    spike(3.4, .2, 5, 2.2, .95, 9.6, '#3f5ac0', pi/2, glow=.3)
    pen = curve([(-10.8, -1.6), (-9.4, 2.4), (-7.8, 3.4), (-8.6, -.4), (-10.0, -2.8), (-6.6, -.8), (-5.4, .6), (-6.2, -1.0), (-4.6, -.6), (-3.8, .7), (-4.2, -1.2), (-2.4, .1),
                 (-1.4, 2.6), (-1.8, -1.0), (0, -.2), (1.4, .8), (1.0, -1.0), (3.4, .2), (6.4, 1.0), (10.6, 1.8)], 8)
    cord([(p.x, 6, p.y) for p in pen], .24, ink('#1a1a26', .5), None, line=0)
    stroke([(-9.6, 6, -3.4), (0, 6, -2.4), (9.4, 6, -3.0)], .17, '#1a1a26', soft=8)


MIST = '#d3cbb5'     # the card's stock at that place (pieces.card, 25:0): the picture ends in it


def towers():
    """The gang's turf from a high window, as in an old brown photograph.

    A row of white stone blocks steps down to the right and is lost in the mist: unbroken piers, thin floors,
    dark flat roofs, cornices that climb to the right, a low block in shadow at the left and light behind.
    The studio camera is orthographic, so the scene is put into perspective here.
    """
    wall(MIST, glow=1.)
    halo(-2.4, 6, 11, '#fff8e6', 15.9, .95)
    halo(-17, 6, 11, '#4e3a22', 15.8, 1.)
    halo(-16, -7, 11, '#1e150c', 15.7, 1.)
    pitch, eye, focus = radians(-22), Vector((4.0, -19, 25)), 15.5
    quads = {}

    def shot(x, y, z):
        x, y, z = x-eye.x, y-eye.y, z-eye.z
        ahead, up = y*cos(pitch)+z*sin(pitch), z*cos(pitch)-y*sin(pitch)
        return Vector((focus*x/ahead-1.4, 14-90/ahead, focus*up/ahead+2.0))

    # left, front, width, depth, height, bays, storey, mist, shade
    for x, y, w, d, h, bays, storey, mist, shade in (
            (-9.6, 0, 8.0, 6, 21.0, 3, 2.7, 0, 1), (-1.2, 3.6, 6.6, 7, 15.2, 3, 2.4, .05, 1), (6.2, 8.0, 6.4, 8, 11.0, 3, 2.3, .24, 1),
            (13.6, 12.6, 6.2, 8, 7.2, 3, 2.2, .50, 1), (21.0, 17.4, 6.0, 8, 3.6, 3, 2.2, .78, 1), (-15.6, 3.2, 5.2, 6, 11.4, 2, 2.5, .04, .34)):
        turn, foot, bay = radians(20), -60, w/bays

        def face(corners, colour):
            """Corners as (along the front, in front of it, height)."""
            points = [shot(x+a*cos(turn)-b*sin(turn), y+a*sin(turn)+b*cos(turn), z) for a, b, z in corners]
            if max(p.z for p in points) > -9:
                quads.setdefault((colour, mist, shade), []).extend(points)

        def front(a0, a1, z0, z1, out, colour):
            face([(a0, -out, z0), (a1, -out, z0), (a1, -out, z1), (a0, -out, z1)], colour)
        face([(0, d, foot), (0, 0, foot), (0, 0, h), (0, d, h)], '#5a4830')
        face([(w, 0, foot), (w, d, foot), (w, d, h), (w, 0, h)], '#463826')
        face([(0, 0, h), (w, 0, h), (w, d, h), (0, d, h)], '#3e3020')
        front(0, w, foot, h, 0, '#34291d')          # the glass, set back between the piers
        for row in range(1, 26):
            z = h-1.2-row*storey
            front(0, w, z, z+.27*storey, .02, '#cbbb96')
        front(0, w, h-1.2, h, .04, '#eee4cb')
        for i in range(bays+1):
            mid, half = i*bay, .17*bay
            front(max(0, mid-half) if i < bays else w-1.6*half, min(w, mid+half) if i else 1.6*half, foot, h-1.0, .06, '#f6efdc')
        front(-.25, w+.25, h-.55, h+.25, .3, '#fffcf2')

    def rgb(colour):
        return [int(colour[i:i+2], 16) for i in (1, 3, 5)]
    for (colour, mist, shade), points in quads.items():
        # shadow goes brown, not grey
        dark = [v*shade*(1 if shade == 1 else warm) for v, warm in zip(rgb(colour), (1.25, 1, .72))]
        tone = '#'+''.join(f'{round(a+(b-a)*mist):02x}' for a, b in zip(dark, rgb(MIST)))
        mesh(points, [tuple(range(i, i+4)) for i in range(0, len(points), 4)], ink(tone, .9, glow=1.), None, line=0)


def unknown():
    """Who knows? A question mark in front of a spread of papers."""
    wall('#cdbd98', glow=.2)
    halo(-9, 0, 15, '#6e5c3e', 15.9, .9)
    for i, (x, z, a) in enumerate(((-11.4, -.6, -34), (-7.8, 1.2, -16), (-3.0, 1.6, 6), (1.6, .6, 24), (4.6, -1.6, 42))):
        leaf = at(x, 9-i*.8, z, 1, (0, a, 0))
        box(-2.9, 2.9, -4.4, 4.4, 0, '#efe6ca', .3, .05, .25, leaf, glow=.2)
        box(-2.0, .2, .8, 3.4, -.4, '#8a7a5a', .3, 0, 0, leaf)
        for q in range(4):
            box(-2.0, 2.0-(q % 2), -.4-q*.95-.2, -.4-q*.95+.2, -.4, '#a89876', .3, 0, 0, leaf)
    wood = k.foil((.05, '#3a2c16'), (.36, '#7a6034'), (.62, '#b8985c'), (.88, '#ecd8a4'), (.97, '#fff8e0'))
    path = curve([Vector(p) for p in ((-6.2, 1.8), (-5.6, 4.0), (-3.4, 5.2), (-1.0, 4.2), (-.6, 2.0), (-2.0, .4), (-3.3, -.8), (-3.4, -2.2))], 8)
    k.cast(path, [1.9]*len(path), -3, 1.6, .4, wood, None, line=.35)
    ball((-3.4, -2.6, -4.0), (1.15, .9, 1.0), wood, None, line=.35)
    plate([(-7.6, -7.2), (.8, -7.2), (.2, -5.6), (-7.0, -5.6)], -3, 2.4, wood, None, .3, line=.35)
    halo(10, 0, 14, '#f4ead0', -12, .95)


BUILDERS = {fn.__name__: fn for fn in (deposit, withdraw, watch, suitcase, liner, piano, ticket, records, goblet, cityview, pages, bang, tune, play, stop, signature, towers,
                                       unknown)}
