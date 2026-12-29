# SPDX-License-Identifier: GPL-3.0-or-later
"""Scenes for the order and report boxes, the specialists' strips and the incident cards."""
from math import cos, hypot, pi, radians, sin

import bpy
from mathutils import Vector

import key_models as k
from key_models import ball, cord, curve, ink, loft, mesh, plate
import order_models as o
from order_models import (arm, at, blob, box, crop, dim, halo, hand, lamp, look, note, person, shape, shoe, stroke, tommy,
                          trouser, wall, wide)

SKIN, WHITE = o.SKIN, o.WHITE


# --- shared props ----------------------------------------------------------

def surface(fn, nu, nv, mat, thick=.25, line=.4):
    """A sheet of paper or cloth through fn(u, v), both 0 to 1."""
    points = [fn(i/nu, j/nv) for j in range(nv+1) for i in range(nu+1)]
    faces = [(j*(nu+1)+i, j*(nu+1)+i+1, (j+1)*(nu+1)+i+1, (j+1)*(nu+1)+i) for j in range(nv) for i in range(nu)]
    data = bpy.data.meshes.new('Sheet')
    data.from_pydata([tuple(p) for p in points], [], faces)
    obj = bpy.data.objects.new('Sheet', data)
    k.coll.objects.link(obj)
    data.materials.append(mat)
    for face in data.polygons:
        face.use_smooth = True
    body = obj.modifiers.new('Body', 'SOLIDIFY')
    body.thickness, body.offset = thick, 0
    if line:
        k.outline(obj, wide(line))
    return obj


def rolled(fold, direction, radius):
    """Curl everything beyond a line on the page round a cylinder towards the viewer."""
    fx, fz = fold
    a = radians(direction)
    nx, nz = cos(a), sin(a)

    def bend(x, y, z):
        d = (x-fx)*nx+(z-fz)*nz
        if d <= 0:
            return x, y, z
        t = d/radius
        along, lift = (radius*sin(t), radius*(1-cos(t))) if t < pi else (-(d-pi*radius), 2*radius)
        return x+(along-d)*nx, y-lift, z+(along-d)*nz
    return bend


def lines(points, radius, colour, fn, **kw):
    """Draw on a sheet: 2D (u, v) strokes a hair above fn."""
    path = []
    for (u0, v0), (u1, v1) in zip(points, points[1:]):
        path += [Vector(fn(u0+(u1-u0)*t/8, v0+(v1-v0)*t/8)) for t in range(8)]
    path.append(Vector(fn(*points[-1])))
    return cord([p+Vector((0, -.28, 0)) for p in path], radius, ink(colour, .8, **kw), None, line=0, n=6)


def spike(x, z, n, outer, inner, y, colour, twist=0., line=0., glow=1.):
    pts = [((inner if i % 2 else outer)*cos(pi*i/n+twist), (inner if i % 2 else outer)*sin(pi*i/n+twist)) for i in range(2*n)]
    return shape([(x+a, z+b) for a, b in pts], y, colour, .3, 0, line, glow=glow)


def round_plate(x, z, r, y, colour, depth=.6, bevel=.2, line=0., root=None, **kw):
    return shape([(x+r*cos(2*pi*i/40), z+r*sin(2*pi*i/40)) for i in range(40)], y, colour, depth, bevel, line, root, **kw)


def desk(z=-6, colour='#7a4322', y=-6):
    box(-60, 60, -60, z, y, colour, 30, .4, .3)


def dollar(at_, scale, colour=None, width=1., line=.8, y=-6, bar=None):
    """The sign itself (key_models.dollar), `scale` high from the middle to just short of the bar's end."""
    gold = colour or k.foil((.02, '#753c05'), (.30, '#b4691a'), (.52, '#f2a01c'), (.66, '#f6bc48'), (.90, '#fdeec0'))
    if not colour and not bar:
        bar = k.lit_gold()
    k.dollar(*at_, .69*scale, .79*scale, .28*scale*width, gold, None, y, .42*scale, .09*scale, wide(line), 1.46, bar,
             max(.2*scale, 1.25*o.unit))


def bowtie(root, colour):
    red = ink(colour, .6)
    for s in (-1, 1):
        plate([(0, -1.86), (s*.62, -1.58), (s*.62, -2.2), (0, -1.94)], -1.36, .25, red, root, .05, line=wide(.25))
    ball((0, -1.38, -1.9), (.16, .12, .16), red, root, line=0)


def cap(root, colour, badge_colour='#e8b43c', peak='#15161c'):
    """A policeman's peaked cap."""
    cloth = ink(colour, .7, glow=.08)
    loft([(.42, 0, 0, 1.06, 1.08), (.78, 0, 0, 1.08, 1.1), (1.05, 0, .02, 1.34, 1.32), (1.32, 0, .04, 1.30, 1.28), (1.42, 0, .04, .9, .9)],
         cloth, root, line=wide(.45))
    loft([(.38, 0, -.12, 1.05, 1.12), (.58, 0, -.02, 1.09, 1.12)], ink(peak, .4), root, line=0)
    mesh([(x, -1.02-.55*(1-(x/1.0)**2), .34-.12*(1-(x/1.0)**2)) for x in (-1, -.6, -.2, .2, .6, 1)] +
         [(x, -.86, .52) for x in (1, .6, .2, -.2, -.6, -1)], [tuple(range(12))], ink(peak, .25), root, line=wide(.3))
    ball((0, -1.36, 1.0), (.22, .1, .26), ink(badge_colour, .3, .3, glow=.2), root, line=wide(.15))


# --- reports ---------------------------------------------------------------

def _wall_map(turned):
    wall('#5c0f14')
    halo(6, 6, 20, '#8a1c1c', 15.9, .8)
    paper, back = ink('#f6e4c2', .8, glow=.2), ink('#d9bf98', .8, glow=.1)
    plan = [((.10, .14), (.10, .90)), ((.36, .14), (.36, .92)), ((.62, .14), (.62, .92)), ((.86, .14), (.86, .92)),
            ((.04, .30), (.96, .30)), ((.04, .52), (.96, .52)), ((.04, .74), (.96, .74))]

    def sheet(dx, dz, dy):
        return lambda u, v: (-13+dx+22*u+3.4*v*u, dy+2.2*sin(3*u+1)*v, 11.6-dz-21*v-2.2*u*(1-v)+6.4*u*v*v)
    under, over = sheet(-1.6, 1.8, 5), sheet(0, 0, 1)
    surface(under, 12, 12, back)
    colour, r = '#c07a4c', .34*o.unit**.7
    if not turned:
        surface(over, 16, 16, paper)
        for a, b in plan:
            lines([a, b], r, colour, over, glow=.2)
        lines([(.62, .30), (.86, .52)], r, colour, over, glow=.2)
        lines([(.36, .52), (.62, .74), (.62, .92)], .62*o.unit**.7, '#c8281a', over, glow=.2)
    else:
        for a, b in plan:
            lines([a, b], r, colour, under, glow=.2)
        bend = rolled((-2.6, 1.0), 232, 3.4)
        page = lambda u, v: bend(*over(u, v))
        surface(page, 40, 40, paper)
        for a, b in plan:
            lines([(a[0], a[1]), (a[0]+(b[0]-a[0])*.42, a[1]+(b[1]-a[1])*.42)], r, colour, page, glow=.2)
    brass = ink('#e8b43c', .25, .4)
    for u in (.12, .5, .88):
        x, y, z = over(u, 0)
        cord([(x, y+2.0*cos(t), z+.4+2.2*sin(t)) for t in (2*pi*i/20 for i in range(20))], .5*o.unit**.5, brass, closed=True, line=wide(.3))


def week():
    _wall_map(False)


def turned():
    _wall_map(True)


def grave():
    look(8)
    wall('#cfdccc', glow=.35)
    for x, w, h in ((-13, 5, 9), (12.6, 4.6, 11), (-6.6, 2, 5)):
        box(x-w/2, x+w/2, -8, h, 11, '#c9c6b4', 2, .8, .3, glow=.15)
    box(-60, 60, -60, -4.4, 8, '#7d9a3c', 2, .2, glow=.12)
    stone = ink('#c3bda8', .8, glow=.1)
    shape([(-8.2, -12), (8.2, -12), (8.2, 7.6), (6.6, 8.6), (0, 13.4), (-6.6, 8.6), (-8.2, 7.6)], 2, stone, 4, .7, .5)
    shape([(-6.4, -12), (6.4, -12), (6.4, 6.6), (0, 11.2), (-6.4, 6.6)], 1.6, '#d8d2bc', 1, .3, .2, glow=.12)
    dark = '#6a5a4c'
    box(-.55, .55, 5.0, 9.6, 1, dark, .6, .1)
    box(-1.7, 1.7, 7.0, 8.1, .9, dark, .6, .1)
    for z, w in ((3.4, 3.8), (1.4, 3.0), (-.6, 3.6)) if not o.small else ((3.0, 3.8), (.2, 3.2)):
        box(-w, w, z-.42, z+.42, 1, '#93806c', .5, .1)
    box(-60, 60, -60, -11.4, -6, '#6c8a30', 2, .2, glow=.12)
    # a wreath leans on the stone
    n = 40
    cord([(.4+5.0*cos(2*pi*i/n), -5, -8.0+4.4*sin(2*pi*i/n)) for i in range(n)], 1.55, ink('#2f5a30', .8), closed=True, line=wide(.45))
    count = 14 if not o.small else 10
    for i in range(count):
        a = 2*pi*i/count
        blob((.4+5.0*cos(a), -6.6, -8.0+4.4*sin(a)), .98*o.unit**.4, '#d8281a' if i % 2 else '#fbf4e4', line=.15, glow=.3)


def stranger():
    """A rival hood keeps watch from behind a corner post."""
    look(2)
    wall('#e6d3bc', glow=.15)
    box(-60, -7, -60, 60, 15, '#cdbba4', 1, 0)
    box(5.5, 60, -60, 60, 15, '#f4e6cc', 1, 0, glow=.15)
    root = person((-.6, 3, 7.0), 3.5, '#8b8a7c', hat=('#7a8268', '#2fae3c'), turn=(4, 0, 34), tilt=(4, 0, 0), tie='#4a4a3c')
    arm(root, [(-2.4, 0, -2.5), (-3.2, -.2, -4.4), (-2.2, -1.3, -5.4)], '#96958a', r=.85, tip=.62)
    arm(root, [(2.4, 0, -2.5), (3.4, -.6, -3.8), (2.6, -1.9, -3.2)], '#96958a', r=.85, tip=.62)
    for s in (-1, 1):
        trouser(root, [(s*.9, 0, -5), (s*1.1, 0, -9)], '#5c5a4e', 1.15, .9)
    tommy((-4.6, -6, -4.6), 2.0, (0, -62, 0), line=.35)
    box(1.9, 4.0, -60, 60, -10, '#6e3a20', 3, .4, .45)
    blob((3.6, -13.6, -2.4), (1.6, 1.2, 1.5), SKIN, line=.35)


def jailed():
    wall('#0f0c0e')
    for a in (((-30, -10.6), (-30, 30)), ((10.6, 30), (-30, 30))):
        (x0, x1), (z0, z1) = a
        box(x0, x1, z0, z1, -4, '#7a4a22', 4, .5, .5)
    box(-11, 11, 11.4, 30, -4, '#7a4a22', 4, .5, .5)
    box(-11, 11, -30, -12.4, -4, '#8a5528', 4, .5, .5)
    for s in (-1, 1):
        box(s*12.6-.3, s*12.6+.3, -12, 12, -4.2, '#4e2c14', .4, 0)
    person((0, 3, .6), 4.3, '#5c5a54', shirt='#efe6cc', tie='#8b8a7c', locks='#8a5a2c', turn=(8, 0, 0), nod=(6, 0, 0))
    steel = ink('#aeb6ba', .25, .5)
    for x in (-6.2, 0, 6.2) if o.small else (-6.6, -.2, 6.6):
        cord([(x, -5.4, -14), (x, -5.4, 14)], .8*o.unit**.4 if x else .6, steel, line=wide(.4))
    for s in (-1, 1):
        arm(None, [(s*8.4, -1, -13), (s*8.8, -4, -9), (s*7.2, -6, -5.4)], '#6a6862', r=2.1, tip=1.7, fist=0)
        hand((s*6.8, -6.8, -2.4), 2.5, (0, -90, 0), curl=(.95,)*4, thumb=(26, .9), cuff=None, flip=-s)


def gang():
    o.recruit()


# --- orders ----------------------------------------------------------------

def gold():
    wall('#8d8a74')
    for i, (x, z, a) in enumerate(((-11, 9, 30), (-3, 12, -12), (8, 11, 24), (12.6, 2, -58), (-13, -1, 70), (-10, -10, -28), (0, -13, 14), (10, -10, 38),
                                   (2, 3, -40), (-5, -3, 16))):
        note((x, 8-i*.4, z), 3.4, (0, a, 0), tone=('#a9ae92', '#c3c6aa', '#989c84')[i % 3])
    halo(0, 0, 16, '#f6cf4a', -1.5, 1.)
    dollar((0, 0), 11.2, line=1.0, y=-8)


def crew():
    look(2)
    wall('#e08a44', glow=.35)
    halo(0, 14, 18, '#fbd07c', 15.9, .9, .7)
    for x, w, h in ((-12, 7, 7), (-4, 5, 10), (4, 6, 8), (12, 8, 6)):
        box(x-w/2, x+w/2, -30, h, 14.6, '#8c4a30', .6, 0)
    for s in (-1, 1):
        person((s*10.2, 3, 6.0), 3.2, '#94271f', hat=(('#9c281e', '#3a1412') if s < 0 else ('#a8422a', '#3a1412')), turn=(4, 0, -s*16), tie='#23364e')
    person((0, -3, 6.2), 3.6, '#244f80', hat=('#21476f', '#121c2c'), turn=(4, 0, 0), tie='#121c2c')
    for a, b in (((-8.6, -8, -6.6), (3.8, -8.4, -8.0)), ((8.6, -9, -7.4), (-3.8, -9.6, -6.4))):
        mid = ((a[0]+b[0])/2, -10, (a[2]+b[2])/2-.6)
        cord(curve([a, mid, b], 8), 2.3, ink('#2f629a', .8, glow=.12), None, line=wide(.45))
        blob(b, (1.6, 1.3, 1.5), SKIN, line=.35)
    for s in (-1, 1):
        cord(curve([(s*8.0, -5, -2.0), (s*9.8, -7, -5.0), (s*8.4, -8.4, -7.2)], 6), 2.35, ink('#2f629a', .8, glow=.12), None, line=wide(.45))


def bats():
    look(2)
    wall('#dfe3e2', glow=.3)
    for x, w, h in ((-12, 5, 9), (-6.4, 3, 12), (2, 4, 13), (7, 5, 10), (13, 4, 12)):
        box(x-w/2, x+w/2, -30, h, 14.6, '#b9bcc0', .6, 0)
        shape([(x-w/2, h), (x+w/2, h), (x, h+2.6)], 14.6, '#b9bcc0', .6, 0)
    person((-10.4, 2, 5.0), 3.0, '#7c1f1c', hat=('#a4281e', '#2c1210'), turn=(4, 0, 18), tie='#e6dcc0')
    person((10.8, 3, 5.0), 3.0, '#6e4426', hat=('#7c4c2a', '#2c1a12'), turn=(4, 0, -18), tie='#e6dcc0')
    person((.4, -3, 7.0), 3.9, '#5b6f86', hat=('#66758a', '#28303c'), turn=(4, 0, 0), tie='#d8d2c0', shirt='#f6efdc')
    wood = ink('#e0ac54', .4)
    path = [(-10.4, -13, -1.0), (-4, -13.5, -4.6), (4.4, -14, -9.4), (7.4, -14, -11.1)]
    cord(curve(path, 8), lambda t: 1.75-1.0*min(1, t*1.25), wood, None, line=wide(.5))
    arm(None, [(8.0, -6, -2.6), (10.4, -9, -8.4), (4.8, -13.4, -9.0)], '#6b8098', r=2.4, tip=1.8, fist=1.7)
    arm(None, [(-7.2, -6, -2.6), (-8.4, -9, -9.6), (.6, -13.0, -7.0)], '#6b8098', r=2.4, tip=1.8, fist=1.7)


def gunner():
    wall('#7c2418')
    halo(14, -2, 20, '#e0642a', 15.9, .9)
    coat = '#b87840'
    person((-3.0, 0, 7.4), 4.0, coat, hat=('#2f68a0', '#152338'), turn=(6, 0, 18), tilt=(4, 0, 0), tie='#a2281c')
    tommy((-1.0, -11, -5.6), 2.35, (0, -4, 0), line=.45)
    arm(None, [(4.6, -5, -2.6), (8.0, -9, -7.0), (5.4, -12.4, -5.8)], '#c88848', r=2.4, tip=1.8, fist=1.7)
    arm(None, [(-10.6, -5, -2.6), (-12.4, -8, -9.6), (-5.0, -13, -8.4)], '#c88848', r=2.6, tip=1.9, fist=1.8)
    x, z = 12.4, -4.7
    halo(x, z, 9, '#ffb648', -14, .9)
    spike(x, z, 8, 5.6, 2.2, -15, '#f59a24', .2)
    spike(x, z, 8, 3.4, 1.4, -15.4, '#fff2b0')


# --- the lawyer's strips ---------------------------------------------------

def _mug(x, z, w, h, turn, hatted):
    box(x-w, x+w, z-h, z+h, -4.6, '#8fa0ae', .4, .05, .2, glow=.15)
    person((x, -7, z+h*.1), w*.52, '#2c3644', hat=(('#2a323e', '#11151c') if hatted else None), locks=None if hatted else '#241a18',
                  turn=(0, 0, turn), eyes=not o.small, line=.2)
    box(x-w-1, x+w+1, z-h-7, z-h, -11, '#e4e8ea', .4, 0, 0, glow=.2)


def wanted():
    wall('#6b3a1e')
    for z in (-12, -4, 4, 12):
        box(-40, 40, z-.25, z+.25, 15.6, '#4a2412', .6, 0)
    at(0, 0, 0, 1, (0, -2, 0))
    box(-9.6, 9.4, -14.2, 13.6, 0, '#e4e8ea', .6, .1, .5, glow=.25)
    dark = '#26303c'
    for x0, x1 in ((-8, -6.6), (-5.4, -2.4), (-1.2, 1.0), (2.2, 4.2), (5.4, 7.6)):
        box(x0, x1, 9.2, 11.8, -.6, dark, .4, 0)
    _mug(-4.4, 3.6, 3.6, 4.0, 0, True)
    _mug(4.4, 3.6, 3.6, 4.0, 62, False)
    for z, w in ((-3.6, 7.4), (-6.0, 5.6), (-8.4, 7.0), (-10.8, 6.2)) if not o.small else ((-4.4, 7.2), (-8.0, 6.2)):
        box(-w, w, z-.6, z+.5, -11.8, dark, .4, 0)
    for x in (-8.6, 8.4):
        blob((x, -.8, 12.6), .7, '#b8301e', line=.2)


def squeal():
    """One leans in to talk, the other cups his ear."""
    wall('#4d7ea4')
    halo(2, 6, 16, '#86b2cc', 15.9, .8)
    person((-6.4, 0, 1.4), 7.6, '#4a2c22', hat=('#cbb48c', '#4a2f1e'), turn=(4, 0, 30), tilt=(2, 0, 0), lift=.05, tie='#8e1f1c', skin='#dca273')
    person((11.6, -6, .4), 6.8, '#1f6a68', locks='#2c1c14', turn=(4, 0, -104), eyes=False, skin='#c98a5c')
    hand((6.6, -15.5, -4.6), 4.3, (0, -72, 0), curl=(.35, .35, .38, .42), thumb=(30, .4), cuff=None, sleeve='#25807a', flip=-1, skin='#cf9360', reach=6)


def justice():
    wall('#14151a')
    halo(0, 13, 24, '#8a929c', 15.9, 1., .5)
    box(-40, 40, -40, -9.0, 6, '#6e7a88', 4, .5)
    halo(0, -12, 18, '#c6d0da', 1.8, .8, .3)
    gold_ = k.foil((.05, '#6a4a1e'), (.35, '#a8803c'), (.60, '#dcb868'), (.85, '#f8e8b0'), (.97, '#fffbe6'))
    loft([(-13.4, 0, 0, 5.8, 5), (-12.2, 0, 0, 5.6, 4.8), (-11.0, 0, 0, 2.4, 2.2), (-9.4, 0, 0, 1.3, 1.3)], gold_, None, line=wide(.5))
    cord([(0, 0, -10), (0, 0, 10.4)], .95, gold_, None, line=wide(.45))
    for z in (-3.6, 3.2):
        ball((0, 0, z), (1.6, 1.5, 1.1), gold_, None, line=wide(.4))
    cord([(2.0*cos(t), -.4, 12.0+2.0*sin(t)) for t in (2*pi*i/24 for i in range(24))], .6, gold_, None, closed=True, line=wide(.4))
    cord(curve([(-12.4, 0, 7.6), (-6, 0, 9.4), (0, 0, 8.4), (6, 0, 9.4), (12.4, 0, 7.6)], 8), .72, gold_, None, line=wide(.45))
    for s in (-1, 1):
        x = s*11.2
        for d in (-3.2, 3.2):
            cord([(x, 0, 8.0), (x+d, 0, -1.6)], .24*o.unit, gold_, None, line=0)
        loft([(-3.8, x, 0, 1.2, 1.2), (-3.2, x, 0, 3.0, 2.6), (-1.6, x, 0, 4.0, 3.4), (-1.2, x, 0, 4.0, 3.4), (-2.6, x, 0, 2.6, 2.2)], gold_, None,
             line=wide(.45))


def ballot():
    """A locked ballot box."""
    look(24)
    wall('#12100f', y=30)
    halo(0, 6, 26, '#5a2c12', 29, .8)
    case = at(0, 6, -3.4, 1, (0, 0, -24))
    wood, dark = ink('#d0701e', .5, glow=.06), ink('#8c4312', .6)
    box(-10.4, 10.4, -13, 8.4, -8, wood, 18, .5, .6, case)
    box(-11.4, 11.4, 7.6, 10.6, -9, wood, 20, .5, .6, case)
    for x in (-10.0, 8.4):
        box(x, x+1.6, -13, 7.4, -8.6, dark, 1, .2, .25, case)
    slot = at(0, 1.4, 10.9, 1, (-90, 0, 0), case)
    box(-5, 5, -1.1, 1.1, -.4, '#140c08', .5, .2, 0, slot)
    ticket = at(.6, 1.4, 11.0, 1, (6, 9, 0), case)
    box(-4, 4, -1, 7.6, 0, '#fbf4e0', .35, .05, .4, ticket, glow=.3)
    for a, b in (((-1.8, 3.6), (.2, 1.8)), ((.2, 1.8), (2.6, 6.0))):
        stroke([(a[0], -.4, a[1]), (b[0], -.4, b[1])], .5*o.unit**.6, '#c8281a', ticket, glow=.2)
    steel = k.foil((.05, '#39434e'), (.35, '#6d7f90'), (.62, '#a9bac8'), (.88, '#eef6fa'), (.97, '#ffffff'))
    lock = at(0, -9.4, 0, 1, (0, 0, 0), case)
    cord(curve([(-2.4, 0, 1.0), (-2.4, 0, 4.4), (0, 0, 6.6), (2.4, 0, 4.4), (2.4, 0, 1.0)], 8), .75, steel, lock, line=wide(.45))
    box(-4, 4, -5.6, 2.2, -1.2, steel, 2.2, .7, .6, lock)
    round_plate(0, -1.0, 1.1, -1.6, '#15181e', .5, .05, 0, lock)
    box(-.5, .5, -3.6, -1.0, -1.6, '#15181e', .5, .05, 0, lock)


def evidence():
    """A knife and a pen lie crossed on the case papers."""
    look(4)
    wall('#c4601e')
    halo(-9, -6, 13, '#5a2410', 15.9, .7)
    for (x, z, a, w, h) in ((2.6, -1, -20, 9.6, 12.6), (-1.4, .4, 6, 9.8, 12.6), (.4, .2, 16, 10, 12.4)):
        sheet = at(x, 8-x*.1, z, 1, (0, a, 0))
        box(-w, w, -h, h, 0, '#f4e8c6', .4, .05, .4, sheet, glow=.2)
        for i in range(5 if not o.small else 3):
            z1 = h-3.2-i*(4.4 if not o.small else 7)
            box(-w+2, w-2-(i % 3)*2.4, z1-.35*o.unit, z1+.35*o.unit, -.5, '#b8a27c', .3, 0, 0, sheet)
    knife = at(0, -1, .6, 1, (0, 42, 0))
    steel = k.foil((.05, '#3a4048'), (.40, '#7c8a96'), (.66, '#b8c4cc'), (.90, '#ffffff'))
    shape([(-14.4, .2), (-11, 1.5), (3, 1.7), (3, -1.5), (-10, -1.3)], -1, steel, .8, .25, .5, knife)
    shape([(3, 2.8), (4.2, 2.8), (4.2, -2.6), (3, -2.6)], -1.4, '#8a6a2c', 1.4, .2, .4, knife)
    cord([(4.2, 0, .1), (11.4, 0, .1)], 1.35, ink('#2c1a14', .4), knife, line=wide(.45))
    quill = at(-1.0, -3.4, -1.0, 1, (0, -44, 0))
    cord([(-9.8, 0, 0), (12.6, 0, 0)], 1.05, ink('#1e2f4c', .25), quill, line=wide(.45))
    cord([(-3.0, 0, 0), (-1.4, 0, 0)], 1.2, ink('#e8b43c', .3, .3), quill, line=wide(.2))
    loft([(-13.6, 0, 0, .08, .08), (-9.8, 0, 0, .8, .8)], ink('#e8c868', .3, .3), quill, axis='x', line=wide(.35))


def _sleeve(tilt, close, with_badge=False):
    """A payment passed inside a cuff: the arm runs off the corner, notes peep out of the sleeve."""
    wall('#101314')
    crop(*close)
    halo(-6, -8, 16, '#3a342c', 15.9, .8)
    root = at(0, 0, 0, 1, (0, tilt, 0))
    tweed = ink('#8f8778', .8, glow=.1)
    # along +X lies the hand; the wide sleeve comes from -X
    loft([(-34, 0, 0, 7, 9.0), (-6, 0, 0, 6.4, 8.0), (3.4, 0, 0, 5.8, 7.2)], tweed, root, axis='x', square=.9, line=wide(.55))
    for z in (-4, 0, 4):
        cord([(-30, -6.4+abs(z)*.35, z), (2.8, -5.6+abs(z)*.35, z*.9)], .16*o.unit, ink('#6d6658', .8), root, line=0)
    loft([(2.8, 0, 0, 5.2, 6.6), (5.0, 0, 0, 5.0, 6.4)], ink('#e8e4d6', .8, glow=.2), root, axis='x', square=.9, line=wide(.4))
    for j, (dz, da) in enumerate(((1.8, 8), (0, 0), (-1.8, -7))):
        note((8.4+j*.5, -5.2-j*.7, dz), 3.0, (0, da, 0), root, tone=('#b9c6b0', '#d3dcc6', '#c6d0b8')[j])
    # his own hand lies behind the notes, another reaches in for them
    hand((9.6, 1.4, 0), 4.0, (0, 0, 0), curl=(.2, .2, .22, .25), thumb=(64, .3), cuff=None, parent=root, skin='#c98f66')
    hand((13.4, -9.4, 6.2), 3.4, (0, 150, 0), curl=(.5, .52, .55, .6), thumb=(40, .5), cuff=None, sleeve='#2c3a4c', parent=root,
                 skin='#d8a078', reach=7)
    if with_badge:
        gold_ = k.foil((.05, '#6e4a14'), (.35, '#b8862c'), (.60, '#e8c050'), (.86, '#fbeeb0'), (.97, '#fffdf0'))
        x, z = 5.2, -6.4
        pts = [(x+8.4*a, z+8.4*b) for a, b in ((-.62, .62), (-.3, .56), (0, .86), (.3, .56), (.62, .62), (.70, .1), (.52, -.46), (0, -.9), (-.52, -.46),
                                               (-.70, .1))]
        shape(pts, -18, gold_, 1.4, .5, .8)
        round_plate(x, z+.3, 3.3, -18.6, '#c98f2e', .8, .2, .25, rough=.3, metal=.3)
        spike(x, z+.3, 5, 2.9, 1.2, -19.2, '#fff6d8', pi/2, .2, glow=.5)


def shield():
    _sleeve(-52, (.94, 2.6, 1.0), True)


def upsleeve():
    _sleeve(-52, (.80, 4.2, 5.2))


def payoff():
    _sleeve(-14, (.80, 6.4, 1.2))


def leaving():
    """He walks out through a lit door and does not come back."""
    look(8)
    crop(.92, 1.0, .6)
    wall('#08090c')
    door = [(-4.0, -12), (7.0, -12), (7.0, 13), (-4.0, 13)]
    shape(door, 14, '#fff6de', .5, 0, glow=1.)
    box(-5.4, -4.0, -12, 14, 13, '#3a3430', 1, .1)
    box(7.0, 8.4, -12, 14, 13, '#3a3430', 1, .1)
    box(-5.4, 8.4, 13, 14.4, 13, '#3a3430', 1, .1)
    shape([(-4.0, -11.6), (7.0, -11.6), (2.4, -30), (-19, -30)], 12, '#e8dcc0', .3, 0, glow=.9)
    leaf = at(-4.4, 12, 0, 1, (0, 0, 58))
    box(-10.4, 0, -13, 13, 0, '#26201e', .8, .1, .3, leaf)
    night = '#0c0d12'
    root = person((1.6, 6, 5.4), 1.5, night, shirt=night, tie=night, hat=(night, night), turn=(4, 0, 172), eyes=False, skin='#17181e', line=.2)
    for s, y in ((-1, 0), (1, -1.6)):
        trouser(root, [(s*.75, 0, -5), (s*.85, y*.4, -7.2), (s*.8, y*.7, -11.6)], night, 1.05, .8, line=.2)
        arm(root, [(s*2.3, 0, -2.5), (s*2.9, 0, -4.4), (s*2.5, -.2, -6.2)], night, skin='#17181e', cuff=None, r=.75, tip=.6, line=.2)
    shape([(.2, -13.2), (3.0, -13.2), (-4.6, -28), (-10.6, -28)], 11.6, '#1a1814', .3, 0)


def rosette():
    wall('#8fc0d8', glow=.35)
    halo(-6, 8, 18, '#d3eaf2', 15.9, .8)
    for x0, x1, tilt, c in ((-5.4, .4, 10, '#fbf6ea'), (-.4, 5.6, -10, '#c8281a')):
        tail = at((x0+x1)/2, 4, -8, 1, (0, tilt, 0))
        shape([(-3, 4), (3, 4), (3, -12), (0, -8.8), (-3, -12)], 0, c, .5, .1, .45, tail, glow=.2)
    n = 20 if not o.small else 14
    x, z = 0, 3.6
    for i in range(n):
        a, b = 2*pi*(i-.5)/n, 2*pi*(i+.5)/n
        m = (a+b)/2
        pts = [(x, 1, z), (x+11.4*cos(a), 0, z+11.4*sin(a)), (x+11.8*cos(m), -1.6, z+11.8*sin(m)), (x+11.4*cos(b), 0, z+11.4*sin(b))]
        mesh(pts+[(p[0], p[1]+1, p[2]) for p in pts], [(0, 1, 2, 3), (7, 6, 5, 4), (1, 5, 6, 2), (2, 6, 7, 3)],
             ink('#d8281a' if i % 2 else '#fff8ec', .6, glow=.25), None, line=wide(.3))
    round_plate(x, z, 6.8, -3, '#d8281a', 1, .4, .5, glow=.15)
    round_plate(x, z, 5.6, -3.4, '#b81e14', .6, .1, .2, glow=.15)
    # a voter's tick
    stroke([(-3.2, -4.4, z+.2), (-1.0, -4.4, z-2.6), (3.6, -4.4, z+3.0)], 1.05*o.unit**.4, '#fff8ec', line=.2, glow=.5)


# --- the accountant's strips -----------------------------------------------

def profits():
    wall('#d9d8d2', glow=.25)
    for i in range(-3, 4):
        box(-30, 30, i*5-.14*o.unit, i*5+.14*o.unit, 15.4, '#b4bcc4', .4, 0)
        box(i*5-.14*o.unit, i*5+.14*o.unit, -30, 30, 15.4, '#b4bcc4', .4, 0)
    dollar((-.4, 0), 12.2, line=.7, y=0)
    stroke([(-17, -2, -2), (-10.4, -2, 5.0), (-5.4, -2, 1.0), (-1.0, -2.6, 6.4), (4.6, -2.6, -1.4), (9.0, -2, 6.6), (17, -2, 11)], .72*o.unit**.6, '#d8281a', line=.2, glow=.2)
    stroke([(-17, -5, -8.4), (-9.0, -5, -7.0), (-3.4, -5, -11.4), (2.4, -5, -8.2), (7.4, -5, -9.0), (11.0, -5, 1.0), (17, -5, 13)], .72*o.unit**.6, '#22409a', line=.2, glow=.2)


def constable():
    wall('#6d6f74')
    halo(0, 0, 21, '#b0b2b6', 15.9, .9)
    green = ink('#2fae46', .5, glow=.3)
    for x, z in ((-11.6, 9.4), (11.6, 9.4), (-12.4, -2.4), (12.4, -2.4), (-4.4, 13.8), (4.8, 13.8), (-12, -12.4), (12, -12.4)):
        dollar((x, z), 4.3, green, width=.9, line=.35, y=10)
    navy = '#1e2c58'
    root = person((0, 0, 6.6), 3.7, navy, shirt=navy, tie=navy, turn=(4, 0, 0))
    cap(root, '#22356a')
    gold_ = ink('#f0c040', .3, .2, glow=.2)
    for z in (-2.4, -3.5, -4.6):
        ball((0, -1.44, z), (.2, .1, .2), gold_, root, line=0)
    spike(5.2, -3.2, 5, 2.0, .9, -6.4, '#f6e6a0', pi/2, .25, .5)
    box(-9.6, 9.6, -13.0, -10.8, -5.6, '#3a2216', 1.2, .2, .35)
    box(-1.6, 1.6, -13.4, -10.4, -6.2, '#f0c040', .8, .2, .3, glow=.15)
    arm(None, [(8.6, -2, -2.8), (11, -6, -9.0), (2.8, -9.4, -6.2)], '#27396c', r=2.3, tip=1.8, fist=1.8)
    arm(None, [(-8.6, -2, -2.8), (-11, -6, -8.6), (-4.0, -9.8, -3.0)], '#27396c', r=2.3, tip=1.8, fist=1.8)
    cord([(-7.4, -11.4, 1.4), (6.6, -11.8, -9.0)], lambda t: 1.15-.3*t, ink('#b8681e', .35), None, line=wide(.45))


def arch():
    wall('#0d0b0d')
    # brick surround: courses left and right, voussoirs over the opening
    for i in range(11):
        z = -16+i*2.9
        for s in (-1, 1):
            for j in range(3):
                x = s*(10.6+j*4.4+(i % 2)*1.6)
                if hypot(x, max(0, z-2)) > 9.8:
                    box(x-2.0, x+2.0, z-1.25, z+1.25, 6, ('#a4583a', '#b86a46', '#934a30')[(i+j) % 3], 3, .2, .2)
    for i in range(13):
        a = pi*(i+.5)/13
        for r in (10.2, 13.6):
            slab = at(r*cos(a), 5, 2+r*sin(a), 1, (0, 90-a*180/pi, 0))
            box(-1.25*r/11, 1.25*r/11, -1.6, 1.6, 0, ('#b86a46', '#a4583a', '#c47a52')[(i+int(r)) % 3], 3, .2, .2, slab)
    halo(0, 2, 13, '#2c4a44', 14, .9)
    copper = k.foil((.05, '#143a24'), (.35, '#3f7a4a'), (.60, '#78b478'), (.86, '#bfe0b0'), (.97, '#f0fbe6'))
    dollar((0, 0), 12.4, copper, line=.9, y=-4)


def accounts():
    """The books, open on a mahogany desk."""
    wall('#8a3c1c')
    halo(10, 10, 20, '#c46a2c', 15.9, .8)
    for i in range(-4, 5):
        stroke([(-30, 15, i*5-6), (30, 15, i*5+6)], .2, '#6a2a12')
    root = at(1.0, 4, -.6, 1, (0, 30, 0))
    box(-13.4, 13.4, -10.6, 10.6, 1.4, '#22409a', 1.4, .3, .5, root)
    page = '#eceae0'
    for s in (-1, 1):
        for j in range(3):
            leaf = at(0, .6-j*.7, 0, 1, (0, 0, s*(8-2.4*j)), root)
            box(min(0, s*12.6), max(0, s*12.6), -10+j*.2, 10-j*.2, 0, page, .4, .15, .3, leaf, glow=.25)
        top = at(0, -1.5, 0, 1, (0, 0, s*3), root)
        for i in range(7 if not o.small else 4):
            z = 8-i*(2.6 if not o.small else 4.4)
            box(min(s*1.6, s*11.4), max(s*1.6, s*11.4), z-.24*o.unit, z+.24*o.unit, -.5, '#8c98ac', .2, 0, 0, top)
        for x in (4.6, 8.4):
            box(s*x-.24*o.unit, s*x+.24*o.unit, -9.4, 9.4, -.6, '#c8503c', .2, 0, 0, top)


# --- specialists -----------------------------------------------------------

def books_man():
    look(5)
    wall('#dcd6c6', glow=.15)
    box(-13.6, 3.2, 3.4, 14.6, 14, WHITE, .8, .1, .4, glow=.25)
    stroke([(-12.4, 13, 6.0), (-8.4, 13, 10.0), (-5.0, 13, 7.4), (-1.0, 13, 12.4), (2.2, 13, 10.4)], .62*o.unit**.6, '#d8281a', glow=.2)
    for i, (tone, w) in enumerate((('#22409a', 1.7), ('#b8281a', 1.5), ('#2f629a', 1.9), ('#d9a93e', 1.3), ('#8c1f1c', 1.6))):
        x = 5.6+i*1.9
        book = at(x, 9, 9.2, 1, (0, 6 if i % 2 else -4, 0))
        box(-w/2, w/2, -3.2, 3.6-i % 2, 0, tone, 3, .15, .25, book)
    box(4.0, 17, -20, 5.6, 8, '#a8aaa4', 6, .3, .4)
    for z in (1.2, -4.6):
        box(5.2, 16, z-2.4, z+2.8, 7.4, '#c3c5be', 1, .3, .3)
        box(9, 12, z-.2, z+1.0, 6.8, '#5a5c58', 1, .2)
    root = person((-3.6, 1, 6.4), 3.8, '#7c1f1c', shirt='#f6efdc', tie='#f6efdc', locks='#7a4a24', turn=(6, 0, 12))
    bowtie(root, '#23262e')
    desk(-10.4, '#b8783c', -3)
    for x, z, a, w in ((-9.4, -11.4, 8, 5), (6.0, -11.6, -10, 5.4), (-1.6, -11.8, 2, 4.6)):
        slip = at(x, -9, z, 1, (-66, 0, a))
        box(-w, w, -3, 3, 0, '#fbf4e0', .3, .05, .25, slip, glow=.3)
    arm(None, [(4.0, -2, -3.6), (6.2, -6, -9.0), (1.0, -9, -9.8)], '#8a2824', r=2.2, tip=1.7, fist=1.6)
    arm(None, [(-11.0, -2, -3.6), (-12.6, -6, -9.0), (-6.4, -9, -9.8)], '#8a2824', r=2.2, tip=1.7, fist=1.6)


def lawyer():
    look(4)
    wall('#5e6a3a')
    for i in range(4):
        z = -9+i*7
        box(-30, 30, z-.6, z+.4, 12, '#6e4122', 3, .2, .3)
        for j in range(12):
            tone = ('#7c1f1c', '#a8622c', '#2f4a38', '#8a6a3c', '#3a2a4a')[(i*5+j*3) % 5]
            box(-16+j*2.8, -13.6+j*2.8, z+.4, z+5.4-(j*i) % 2, 12.6, tone, 2, .15, .2)
    root = person((0, 0, 6.8), 4.0, '#1d1c22', shirt='#f6efdc', tie='#a4241a', locks='#7a4a24', turn=(4, 0, -8))
    bowtie(root, '#c8281a')
    shape([(-2.4, -4.6), (2.4, -4.6), (3.0, -17), (-3.0, -17)], -5.6, '#a4241a', .8, .2, .3)
    for z in (-7.4, -10.4, -13.4):
        blob((0, -6.8, z), .5, '#f0c040')
    for s in (-1, 1):
        arm(None, [(s*8.8, -1, -2.6), (s*11.6, -4, -10.4), (s*4.4, -8.6, -5.2)], '#2a2930', r=2.6, tip=2.0, fist=1.8)
        blob((s*3.6, -9.8, -3.2), (.8, .7, 1.3), SKIN, line=.3)
    desk(-13.2, '#8a5528', -4)
    for x, a in ((-10, 10), (9.6, -8)):
        slip = at(x, -9, -13.4, 1, (-66, 0, a))
        box(-5.4, 5.4, -3, 3, 0, '#fbf4e0', .3, .05, .25, slip, glow=.3)


def heavy():
    """The bodyguard: a drum gun across his chest, the boss's car behind him."""
    look(3)
    wall('#8a5e44')
    for i in range(6):
        box(-40, 40, 14.6-i*2.7, 14.9-i*2.7, 15.4, '#6e4632', .5, 0)
    # A saloon seen from the side: roof, windows either side of him, bonnet and headlamp.
    car = at(.6, 8, -.6, 1)
    body, dark = ink('#b4aa98', .35, glow=.08), ink('#6d655a', .5)
    shape([(-24, -14), (24, -14), (24, 2.6), (15.6, 3.8), (13.4, 12.4), (11.8, 13.6), (-24, 13.6)], 0, body, 5, .9, .5, car)
    for x0, x1 in ((-14.6, -6.8), (-5.4, 3.0), (4.4, 12.0)):
        box(x0, x1, 4.6, 11.4, -.4, dark, .6, .5, .3, car)
        box(x0+.6, x1-.6, 5.2, 10.8, -.8, '#cfe2e6', .5, .4, 0, car, glow=.35)
    box(-24, 24, 2.6, 3.4, -.6, dark, .6, .1, 0, car)
    round_plate(16.2, .6, 2.1, 5.8, '#fff2c0', 1.4, .5, .45, glow=.4)
    coat = '#7c3f20'
    person((1.0, 0, 5.8), 4.2, coat, hat=('#6e2a1a', '#d8281a'), turn=(4, 0, 18), tilt=(3, 0, 0), tie='#c8281a')
    gun = tommy((-1.4, -11, -4.6), 2.5, (0, 47, 0), line=.5)
    gun.scale.x = -2.5
    arm(None, [(-7.8, -2, -4), (-12.4, -6, -9.6), (-7.0, -12.4, -.6)], '#8c4a28', r=2.5, tip=1.9, fist=1.8)
    arm(None, [(9.8, -2, -4), (12.6, -6, -11.6), (4.6, -13, -9.6)], '#8c4a28', r=2.5, tip=1.9, fist=1.8)


# --- single frames ---------------------------------------------------------

# A crowd on the pavement: place, size, turn, coat, felt, legs. The two in front stand clear of the rest.
CROWD = ((-4.7, 7, 7.6, 2.35, 10, '#9a6432', '#c06e2c', '#4a3422'), (.1, 9, 9.0, 2.35, 0, '#8c2024', '#7c1a1e', '#3a1416'),
         (4.8, 7, 7.7, 2.35, -12, '#25252d', '#3c3c48', '#1e1e24'),
         (-9.4, 0, 4.4, 3.0, 20, '#6c6a2e', '#5c5a26', '#55534a'), (9.4, -1, 4.4, 3.0, -20, '#77797a', '#54582a', '#5a5a34'))


def _limbs(root, coat, legs, front, **hand_):
    for t in (-1, 1):
        trouser(root, [(t*.85, 0, -5), (t*1.0, 0, -10)], legs, 1.15, .9)
        bend = [(t*2.4, 0, -2.5), (t*3.0, -.3, -4.2), (t*1.5, -1.6, -4.9)] if front else [(t*2.4, 0, -2.5), (t*2.9, 0, -4.4), (t*2.6, 0, -6.4)]
        arm(root, bend, coat, r=.85, tip=.66, **hand_)


def _crowd(ringed):
    """`ringed` men stand inside one red line, as if drawn round them with a pencil."""
    look(2)
    wall('#b9a6a0')
    halo(0, 9, 20, '#ded0ca', 15.9, .9, .6)
    box(-40, 40, -40, -13.6, 14, '#8f7f78', 1, 0)
    red, back = '#e8241a', 12 if len(ringed) > 1 else 3.5
    flat = ink(red, 1, glow=1.)
    for i in ringed:
        x, y, z, size, turn, *_ = CROWD[i]
        root = person((x, back, z), size, red, shirt=red, tie=red, hat=(red, red), turn=(4, 0, turn), tilt=(2, 0, 0), skin=red, eyes=False)
        _limbs(root, red, red, y < 5, fist=0, cuff=None)
        for part in root.children_recursive:
            if part.type == 'MESH':
                part.data.materials.clear()
                part.data.materials.append(flat)
                part.modifiers.clear()
                puff = part.modifiers.new('Rim', 'SOLIDIFY')
                puff.thickness, puff.offset = .36*o.unit**.3, 1
    for x, y, z, size, turn, coat, felt, legs in CROWD:
        root = person((x, y, z), size, coat, hat=(felt, '#2c1a12'), turn=(4, 0, turn), tilt=(2, 0, 0), tie='#d8d2c0' if y < 5 else '#2a1c18', shirt='#f4efe2')
        _limbs(root, coat, legs, y < 5)


def pals():
    """The whole gang."""
    _crowd(range(5))


def pal():
    """One man out of the crowd."""
    _crowd((4,))


def pointer():
    wall('#f0dab4', glow=.2)
    street = '#c09a78'
    for i in range(-4, 5):
        w = .42*o.unit**.7
        box(-30, 30, i*4.2-w, i*4.2+w, 14.8, street, .4, 0)
        box(i*4.2-w, i*4.2+w, -30, 30, 14.7, street, .4, 0)
    stroke([(-17, 13.6, 3), (-11.4, 13.6, 1.6), (-9.0, 13.6, -4), (-13.4, 13.6, -10), (-17, 13.6, -12)], 2.1, '#5a92b8', soft=8)
    stroke([(-7, 13.6, 17), (-5.0, 13.6, 11.4), (-8.4, 13.6, 8.0), (-17, 13.6, 7)], 1.9, '#5a92b8', soft=8)
    x, z = .4, -4.2
    shape([(x-2.6, z-2.6), (x+2.6, z-2.6), (x+2.6, z+2.6), (x-2.6, z+2.6)], 12, '#8c1c14', .8, .1, .3)
    shape([(x-1.2, z-1.2), (x+1.2, z-1.2), (x+1.2, z+1.2), (x-1.2, z+1.2)], 11, '#fbe7c0', .8, .1, 0, glow=.3)
    arrow = at(x+2.2, 4, z+2.4, 1, (0, 45, 0))
    plate([(0, 0), (6.0, 6.4), (6.0, 3.0), (15.6, 3.0), (15.6, -3.0), (6.0, -3.0), (6.0, -6.4)], -2, 2.4, ink('#e0281a', .36, glow=.12), arrow, .7, segments=1,
          line=wide(.8))
    arrow.rotation_euler.y = radians(-45)


def report():
    root = at(0, 0, 0, 1, (0, -6, 0))
    box(-8.4, 8.4, -11, 11, 0, '#fffaf0', .6, .3, .7, root, glow=.4)
    for z, x1 in ((7.4, 6), (4.0, 3.6), (.6, 6), (-2.8, 4.4)) if not o.small else ((6.6, 6), (1.6, 3.6), (-3.4, 5)):
        box(-6, x1, z-.75*o.unit**.4, z+.75*o.unit**.4, -.5, '#8a6a50', .3, 0, 0, root)
    round_plate(4.6, -7.0, 2.8, -1, '#c8281a', .6, .2, .3, root)


def alert():
    halo(-3, 4, 15, '#ffffff', 10, .8)
    dark = ink('#17181e', .22)
    loft([(-2.4, 0, 0, 1.5, 1.4), (3, 0, 0, 2.5, 2.3), (9.4, 0, 0, 3.3, 3.0), (12.2, 0, 0, 2.7, 2.5), (13.2, 0, 0, 1.2, 1.1)], dark, None, line=wide(.4))
    ball((0, 0, -8.4), (3.2, 3.0, 3.2), dark, None, line=wide(.4))
    stroke([(-1.3, -2.6, 3), (-1.7, -2.8, 9.6)], .6, '#dfe6ee', glow=.6)
    blob((-1.1, -2.9, -7.2), (.8, .4, .7), '#dfe6ee', glow=.6)


def clip():
    root = at(0, 0, -.4, 1, (0, -20, 0))
    box(-9.6, 9.6, -12.4, 11.4, 1, '#8a5428', 1, .8, .7, root)
    box(-8.2, 8.2, -11.2, 9.6, 0, '#fffaf0', .5, .1, .3, root, glow=.4)
    for i in range(5 if not o.small else 4):
        z = 5.6-i*(3.4 if not o.small else 4.4)
        box(-6.4, 6.4 if i % 3 != 2 else 2.4, z-.62*o.unit**.4, z+.62*o.unit**.4, -.5, '#7c8a34', .3, 0, 0, root)
    steel = k.foil((.05, '#23282e'), (.40, '#5c666e'), (.66, '#a4b0b6'), (.92, '#ffffff'))
    shape([(-4.6, 8.4), (4.6, 8.4), (3.6, 11.2), (1.8, 11.6), (1.8, 13.4), (-1.8, 13.4), (-1.8, 11.6), (-3.6, 11.2)], -1.4, steel, 1.4, .4, .6, root)


def _letter(name, x, z, w, h, t, y, mat):
    bars = {'E': [(0, 0, t, h), (0, 0, w, t), (0, h-t, w, h), (0, h/2-t/2, w*.8, h/2+t/2)],
            'I': [(w/2-t/2, 0, w/2+t/2, h), (w*.14, 0, w*.86, t*.8), (w*.14, h-t*.8, w*.86, h)],
            'T': [(w/2-t/2, 0, w/2+t/2, h), (0, h-t, w, h)]}
    if name == 'X':
        for a, b in ((0, w), (w, 0)):
            plate([(x+a-t*.55, z), (x+a+t*.55, z), (x+b+t*.55, z+h), (x+b-t*.55, z+h)], y-a*.02, .6, mat, None, 0, line=0)
        return
    for i, (x0, z0, x1, z1) in enumerate(bars[name]):
        plate([(x+x0, z+z0), (x+x1, z+z0), (x+x1, z+z1), (x+x0, z+z1)], y-.04*i, .6, mat, None, 0, line=0)


def exit():
    """The brass sign over the way out, between red curtains."""
    wall('#5c1410')
    halo(0, 8, 24, '#a84a20', 15.9, .9)
    for x in (-16, -11.6, -7.4, 7.4, 11.6, 16):
        loft([(-30, x, 10, 2.5, 2), (30, x, 10, 2.5, 2)], ink('#7c1a14', .7), None, line=wide(.2))
    brass = k.foil((.05, '#6a4a14'), (.36, '#a8803c'), (.62, '#e8c868'), (.88, '#fdf2c0'), (.97, '#fffdf0'))
    plate([(-18.6, -7), (18.6, -7), (18.6, 7), (-18.6, 7)], 0, 2.4, brass, None, 1.4, line=wide(.9))
    plate([(-16.6, -5.2), (16.6, -5.2), (16.6, 5.2), (-16.6, 5.2)], -.6, 1, ink('#f0d078', .5, glow=.2), None, .4, line=wide(.35))
    dark = ink('#17120e', .5)
    for name, x in zip('EXIT', (-14.2, -6.8, 1.6, 7.2)):
        _letter(name, x, -3.8, 5.6 if name != 'I' else 4.6, 7.6, 1.9, -1.4, dark)


def _knob(turn):
    brass = k.foil((.02, '#4e3a18'), (.34, '#8c6c34'), (.58, '#c8a860'), (.84, '#f4e4a8'), (.97, '#fffdf0'))
    loft([(-2, 0, 0, 13.4, 13.4), (0, 0, 0, 13.4, 13.4), (2.6, 0, 0, 11.6, 11.6), (4.2, 0, 0, 7.4, 7.4), (4.8, 0, 0, 1, 1)], brass, at(0, 0, 0, 1, (90, 0, 0)),
         line=wide(.8))
    root = at(0, -6, 0, 1, (0, turn, 0))
    plate([(-8.4, 0), (4.6, 7.4), (2.4, 0), (4.6, -7.4)], -1.4, 1.6, ink('#5c1410', .4), root, .5, segments=1, line=wide(.6))


def back():
    _knob(0)


def next_():
    _knob(180)


# --- incident cards: eighty pixels, so a whole figure and its setting ------

def hostage():
    o.captive()


def slumped():
    """Shot where he stood: he sits against the wall with the rifle still in his hand."""
    look(9)
    wall('#8a5a30')
    halo(4, 8, 22, '#b47a40', 15.9, .8)
    halo(8, 8, 9, '#8c2a18', 15.8, .55)
    box(-60, 60, -60, -7.6, 14, '#6e4e34', 1, 0)
    tweed, dark = '#b8792e', '#5c3a20'
    stroke([(1.6, 2, -8.8), (8.6, -3, .2), (11.4, -6, -9.4)], lambda t: 3.0-.8*t, dark, line=.4, soft=8)
    shoe((12.4, -7, -11.6), 1.25, (0, 14, -24), '#7a3e1c')
    stroke([(-1.6, 1, -9.0), (-6.4, -5, -8.6), (-9.6, -8, -13.4)], lambda t: 3.0-.8*t, dark, line=.4, soft=8)
    shoe((-10.4, -9, -14.8), 1.25, (0, 8, 34), '#7a3e1c')
    person((.6, 3, 5.6), 3.1, tweed, hat=('#8c5a34', '#c8281a'), turn=(12, 4, 10), nod=(26, 4, 0), tilt=(8, 0, 0), tie='#a2281c', shirt='#f6efdc')
    blob((-.4, -2.6, -4.0), (1.1, .4, 1.3), '#c3241a', glow=.2)
    arm(None, [(8.0, 2, -2.4), (9.6, -2, -6.4), (4.6, -5, -7.2)], '#c88838', r=2.0, tip=1.5, fist=1.5)
    arm(None, [(-6.6, 2, -2.4), (-9.6, -2, -6.2), (-8.0, -6, -2.6)], '#c88838', r=2.0, tip=1.5, fist=1.5)
    gun = at(-7.6, -8, -2.0, 1, (0, 66, 0))
    stroke([(-13.4, 0, .3), (1, 0, .3)], .42, '#3c444c', gun, .3)
    stroke([(-6, -.1, -.4), (2, -.1, -.3)], .55, '#8a4f24', gun, .3)
    shape([(1.6, .7), (9.8, -1.2), (10, -3.6), (8.4, -3.6), (3, -1.2), (1.4, -.9)], -.5, '#8a4f24', 1, .2, .35, gun)


def body():
    """A man on the floor, blood on the wall and his revolver out of reach."""
    look(16)
    wall('#96683a', y=12)
    for i in range(5):
        z = 15-i*4.4
        box(-40, 40, z-.12, z+.12, 11.8, '#6e4826', .4, 0)
        for x in range(-24, 25, 8):
            box(x+(i % 2)*4-.12, x+(i % 2)*4+.12, z-4.4, z, 11.8, '#6e4826', .4, 0)
    mesh([(-60, -60, -9), (60, -60, -9), (60, 12, -9), (-60, 12, -9)], [(0, 1, 2, 3)], ink('#a07a56', .9), None, line=0)
    box(-10.6, -2.4, 7.6, 15.6, 11, '#e4dcc4', .8, .1, .4)
    box(-9.6, -3.4, 8.6, 15, 10.4, '#6e7470', .4, 0)
    for x, z, r in ((6.4, 11.4, 1.8), (9.4, 13.0, 1.3), (4.0, 13.4, 1.0), (8.2, 9.6, 1.1), (10.8, 10.4, .8), (3.0, 10.6, .6)):
        blob((x, 11.4, z), (r, .2, r), '#a81c14', glow=.15)
    for x, z0, z1 in ((5.4, 10, 3.4), (7.2, 9.6, 5.6), (8.8, 9, 2.0)):
        box(x-.28, x+.28, z1, z0, 11.3, '#a81c14', .3, 0, glow=.15)
    # lying on his side with one knee up
    grey, dark = '#7d8084', '#5e6164'
    stroke([(-2.6, 3, -7.0), (-3.4, 0, .8), (-9.4, -2, -6.4)], lambda t: 2.7-.8*t, grey, line=.4, soft=8)
    stroke([(-3.0, 5, -7.6), (-9, 4, -7.2), (-14.4, 2, -7.8)], lambda t: 2.7-.8*t, dark, line=.4, soft=8)
    for x, y, a in ((-10.6, -3, 8), (-15.4, 1, 14)):
        shoe((x, y, -8.0), .95, (0, a, 200), '#2c2226')
    shirt = ink('#f3ead2', .8, glow=.15)
    loft([(-3.6, 2, -6.0, 3.0, 2.7), (0, 1.6, -5.4, 3.4, 3.3), (4.4, 1, -5.2, 3.7, 3.5), (6.6, .8, -5.6, 2.6, 2.6)], shirt, None, axis='x', line=wide(.45))
    loft([(-3.0, 3.4, -7.4, 3.4, 1.7), (5.8, 2.6, -7.2, 4.2, 2.0)], ink('#b8792e', .8, glow=.1), None, axis='x', line=wide(.4))
    k.fuse([k.ball((10.0, 0, -5.8), (2.6, 2.4, 2.4), ink(SKIN, .7, glow=.3), line=0), k.ball((11.4, -1.8, -6.6), (1.2, 1.0, 1.0), ink(SKIN, .7, glow=.3), line=0)], .2,
           ink(SKIN, .7, glow=.3), None, line=wide(.4))
    k.ball((11.0, .9, -4.9), (2.6, 2.2, 2.3), ink('#5a3418', .6), None, line=wide(.4))
    arm(None, [(5.6, -2.4, -4.4), (2.0, -5, -5.6), (-1.4, -7, -7.6)], '#f3ead2', r=1.5, tip=1.1, cuff=None, fist=1.1)
    arm(None, [(6.6, -2, -5.6), (6.0, -6, -7.4), (11, -8, -8.0)], '#f3ead2', r=1.5, tip=1.1, cuff=None, fist=1.1)
    mesh([(12+3.6*cos(t)*(1+.2*sin(3*t)), -3+3.2*sin(t), -8.9) for t in (2*pi*i/24 for i in range(24))], [tuple(range(24))], ink('#8e1610', .2, glow=.1), None, line=0)
    gun = at(-10.4, -13, -8.0, 1.0, (-24, 10, 0))
    steel = k.foil((.05, '#30363c'), (.42, '#76828c'), (.70, '#bcc8d0'), (.93, '#ffffff'))
    box(-6, 1.4, .4, 1.8, 0, steel, 1.2, .3, .4, gun)
    round_plate(1.6, .6, 1.7, -.6, steel, 2, .3, .4, gun)
    shape([(2.4, 1.8), (4.6, 1.4), (6.4, -4.6), (3.6, -4.8), (2.4, -.6)], 0, '#7a3e1c', 1.4, .3, .4, gun)


def market():
    """The neighbourhood on a busy corner."""
    look(7)
    wall('#5c4030')
    box(-60, -5.4, -20, 14.8, 12, '#d8cdb4', 2, .2, .3)
    box(-4.4, 5.6, -20, 14, 13, '#3a2a28', 1, .1)
    box(6.4, 14.8, -20, 14.8, 11, '#e6dcc4', 2, .2, .3, glow=.1)
    for z in (12, 7.6, 3.2):
        for x in (8, 12.4):
            box(x-1.8, x+1.8, z-1.8, z+1.8, 10.4, ('#c9b896', '#a4b4b8', '#d8a878')[int(z+x) % 3], .5, .05, .2)
    awning = [('#c8281a' if i % 2 else '#f6efdc') for i in range(8)]
    for i, tone in enumerate(awning):
        x = -16+i*1.6
        mesh([(x, 11, 14.8), (x+1.6, 11, 14.8), (x+1.6, 5, 10.8), (x, 5, 10.8), (x, 11.5, 14.8), (x+1.6, 11.5, 14.8), (x+1.6, 5.5, 10.8), (x, 5.5, 10.8)],
             [(0, 1, 2, 3), (7, 6, 5, 4), (3, 2, 6, 7), (0, 3, 7, 4), (1, 5, 6, 2)], ink(tone, .7, glow=.15), None, line=0)
    person((1.6, 8, 9.4), 2.3, '#2f66a4', hat=('#c0281a', '#3a1412'), turn=(4, 0, -6), tie='#1c2c48')
    for a, b in (((-3.4, 3, 1.6), (4.0, 2.6, .6)), ((6.6, 2.4, 1.0), (-.6, 2, 1.8))):
        cord(curve([a, ((a[0]+b[0])/2, 1.4, a[2]-1), b], 8), 1.45, ink('#3a74b4', .8, glow=.12), None, line=wide(.4))
        blob(b, 1.05, SKIN, line=.3)
    # a counter with papers, then the crowd in front of it
    box(-2.6, 12, -20, -3.0, 4, '#8a5a34', 5, .3, .4)
    top = at(4, 3, -2.8, 1, (-62, 0, -8))
    box(-5.6, 6.4, -3, 3, 0, '#fbf4e0', .4, .1, .3, top, glow=.25)
    for i in range(4):
        box(-4.8, 5.6, -2+i*1.3, -1.6+i*1.3, -.4, '#9a9484', .2, 0, 0, top)
    person((-9.4, 0, 5.2), 2.9, '#f0ead8', shirt='#f0ead8', hat=('#3f78a8', '#26405c'), turn=(4, 0, 158), eyes=False)
    arm(None, [(-3.6, -3, -2.6), (-1.8, -6, -6.4), (.6, -5, -5.2)], '#f6f0e0', r=1.9, tip=1.4, cuff=None, fist=1.2)
    person((13.4, -2, 5.6), 2.7, '#b98a54', shirt='#b98a54', hat=('#8a8f94', '#3c4046'), turn=(4, 0, -118), eyes=False)
    person((-.6, -10, -5.6), 2.5, '#6a3a22', shirt='#fbf4e4', tie='#fbf4e4', hat=('#d0301e', '#7c1a12'), turn=(10, 0, 0), tilt=(-4, 0, 0))
    shape([(-3.2, -11.6), (2.0, -11.6), (3.2, -24), (-4.4, -24)], -14.6, '#fbf4e4', .8, .2, .35, glow=.2)
    for s in (-1, 1):
        shape([(s*6.8-.6, -13), (s*17-.6, -20), (s*17-.6, -30), (s*2-.6, -30)], -15, '#2f6f9c' if s < 0 else '#3a7a5c', 1, .3, .4)
        for i in range(6):
            blob((s*(8+i*1.5)-.6, -16.6, -16.4-i*1.0-(i % 2)), .95, ('#d8281a', '#fbf4e4')[(i+(s > 0)) % 2], line=.2, glow=.15)


def premises():
    """An empty shop to let: pale columns, a dark doorway and a notice in the window."""
    look(3)
    wall('#8d948a')
    box(-60, 60, 11.6, 16, -4, '#4a2420', 3, .3, .5)
    box(-60, 60, 10.4, 11.8, -5, '#e8e6d4', 4, .3, .4, glow=.1)
    for i in range(7):
        box(-13.4+i*4, -11.0+i*4, 13, 14.8, -4.4, '#e8dcb8', .5, .1)
    # the recess
    box(-7.4, 4.0, -20, 10.4, 12, '#1d211e', 1, 0)
    for s, x in ((1, -7.6), (-1, 4.2)):
        side = at(x, 0, 0, 1, (0, 0, s*66))
        box(min(0, s*12), max(0, s*12), -20, 10.2, 0, '#5c665c', .6, .1, .3, side)
        box(min(s*1.4, s*10.6), max(s*1.4, s*10.6), -4, 8.6, -.4, '#9cae9c', .4, .1, .2, side, glow=.2)
    door = at(-1.4, 11, 0, 1)
    box(-3.4, 3.4, -20, 7.4, 0, '#3f5a44', 1, .2, .4, door)
    box(-2.4, 2.4, -3.4, 6.2, -.5, '#c8d09c', .5, .1, .25, door, glow=.35)
    for x in (-9.0, 5.6):
        box(x-1.5, x+1.5, -20, 10.4, -3, '#eeecdc', 3, .5, .5, glow=.12)
        box(x-2.1, x+2.1, 8.6, 10.4, -3.6, '#eeecdc', 4, .3, .4, glow=.12)
        box(x-2.1, x+2.1, -14, -12, -3.6, '#d8d6c4', 4, .3, .4)
    for x0, x1 in ((-30, -10.8), (7.4, 30)):
        box(x0, x1, -20, -7.0, -1, '#5e6a5e', 3, .4, .45)
        box(x0, x1, -7.0, 8.6, 1, '#74867c', 1, .1, .3, glow=.12)
        stroke([(x0+(2 if x0 > 0 else 14), .4, 7.4), (x0+(0.6 if x0 > 0 else 11), .4, -4)], .5, '#b8ccc0', glow=.3)
    bill = at(11.4, -1, 1.4, 1, (0, -8, 0))
    box(-4.4, 4.4, -3.0, 3.4, 0, '#fbf6e6', .3, .05, .35, bill, glow=.3)
    for z, w in ((1.8, 3.4), (.2, 2.8), (-1.4, 3.2)):
        box(-w, w, z-.35, z+.35, -.4, '#5a5a54', .3, 0, 0, bill)
    mesh([(-60, -60, -14.2), (60, -60, -14.2), (60, 12, -14.2), (-60, 12, -14.2)], [(0, 1, 2, 3)], ink('#b0b2a4', .9), None, line=0)


def office():
    """Nobody at the desk: a chair pushed back, a green lamp, the books left open."""
    look(25)
    dim(.55, .8, .6)
    wall('#1c1310')
    halo(-12, 11, 17, '#4a7a4c', 15.9, .9)
    for x in (4, 10, 16):
        box(x-.3, x+.3, -4, 30, 15.4, '#2c1c14', .6, 0)
    box(4.4, 30, 7, 30, 12, '#2a1a14', 3, .3, .3)
    wood = '#8a5530'
    chair = at(3.4, 7, 0, 1, (0, 0, 14))
    for x in (-5.4, 5.4):
        box(x-.75, x+.75, -16, 9.6, 0, wood, 1.5, .3, .4, chair)
    for z, h in ((8.0, 1.7), (4.2, .9), (.6, .9)):
        box(-5.6, 5.6, z-h, z+h, -.2, '#9c6236', 1.2, .4, .4, chair)
    desk(-6.4, '#7a3f22', -30)
    mesh([(-60, -22, -6.3), (60, -22, -6.3), (60, 2, -6.3), (-60, 2, -6.3)], [(0, 1, 2, 3)], ink('#8a4a28', .35), None, line=0)
    lampshade = ink('#3f9a5c', .25, glow=.35)
    loft([(6.4, -12.4, -4, 7.2, 5.4), (7.2, -12.4, -4, 7.0, 5.2), (11.6, -12.4, -4, 3.2, 2.6), (12.2, -12.4, -4, 2.4, 2)], lampshade, None, line=wide(.5))
    cord([(-12.4, -4, -6), (-12.4, -4, 7)], .55, ink('#d9a93e', .3, .4), None, line=wide(.3))
    loft([(-6.4, -12.4, -4, 3.2, 2.6), (-5.4, -12.4, -4, 2.8, 2.3)], ink('#d9a93e', .3, .4), None, line=wide(.35))
    lamp((-11, -9, 5), 5200, '#ffe7b0', 2)
    lamp((6, -16, 14), 5200, '#ffdca0', 4)
    _ledger(1.6, -19.0, -6.2)


def _ledger(x0, y0, z0):
    """An account book lying open and flat on the desk, seen from the chair opposite: its far edge is narrower."""
    half, deep, rise, away = 12.2, 16.5, .2, .27
    cover, red, blue = ink('#7c1f1c', .5), '#c0402e', '#7f93a6'

    def leaf(side, u, v, lift=0.):
        # u from the gutter to the fore-edge, v from the reader away; the page swells beside the gutter
        swell = (1.5*sin(pi*min(1, u*1.25+.06))*(1-u)+.4*(1-u))*(1-.25*v)
        return Vector((x0+side*(.25+half*u)*(1-away*v), y0+deep*v, z0+.8+rise*v+swell+lift))
    # boards and the block of pages under the open leaves
    for grow, drop, mat in ((.9, 1.1, cover), (.35, .45, ink('#e2d2a8', .8, glow=.1))):
        for side in (-1, 1):
            quad = [leaf(side, u, v) for u, v in ((-.02, 0), (1, 0), (1, 1), (-.02, 1))]
            for p, (sx, sy) in zip(quad, ((0, -1), (1, -1), (1, 1), (0, 1))):
                p.x, p.y, p.z = p.x+side*sx*grow, p.y+sy*grow, z0+rise*(p.y-y0)/deep+.9-drop
            under = [p-Vector((0, 0, .7)) for p in quad]
            mesh(quad+under, [(0, 1, 2, 3), (7, 6, 5, 4)]+[(i, (i+1) % 4, (i+1) % 4+4, i+4) for i in range(4)], mat, None, line=wide(.4))
    page = ink('#fbf5e2', .8, glow=.35)
    for side in (-1, 1):
        surface(lambda u, v: leaf(side, u, v), 14, 4, page, .15, .35)

        def on(u, v):
            return leaf(side, u, v, .18)
        for i in range(6):
            v = .13+.125*i
            lines([(.10, v), (.93, v)], .15, blue, on, glow=.2)
        lines([(.10, .90), (.93, .90)], .3, '#5a4a3a', on)
        for u in (.62, .80):
            lines([(u, .06), (u, .95)], .15, red, on, glow=.2)
        for i in range(5):
            v = .19+.125*i
            lines([(.14, v), (.36+.05*((i*3) % 4), v)], .26, '#4a4038', on)
            lines([(.66, v), (.75, v)], .26, '#4a4038', on)
    # the shadow in the gutter
    cord([leaf(1, -.03, v/6, -.1) for v in range(7)], .32, ink('#4a3022', .9), None, line=0)


BUILDERS = {fn.__name__.rstrip('_'): fn for fn in (
    week, turned, grave, stranger, jailed, gang, gold, crew, bats, gunner, wanted, squeal, justice, ballot, evidence, shield, upsleeve,
    leaving, rosette, profits, payoff, constable, arch, accounts, books_man, lawyer, heavy, pals, pal, pointer, report, alert, clip, exit, back, next_,
    hostage, slumped, body, market, premises, office)}
