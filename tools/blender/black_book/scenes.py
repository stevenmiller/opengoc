# SPDX-License-Identifier: GPL-3.0-or-later
"""What the old boss drew in the Little Black Book, set up as he saw it (Blender 5.2 or later).

tools/make_black_book_art.py runs this and draws the photographs in graphite (pencil.py). To try one scene:

    blender -b --factory-startup -P tools/blender/black_book/scenes.py -- OUT [scene ...]

Each scene is lit and photographed in grey, with what its outlines need beside it, as OUT/scene.npz. Everything here is
our own work.
"""
from math import cos, pi, radians, sin, tau
import os
from pathlib import Path
import random
import sys

import bpy

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
from book_kit import COUNT, add, box, bundle, camera, group, lamp, lathe, paint, start, tube  # noqa: E402


def safe():
    """Raids: the safe stands open."""
    iron, dark, steel = paint('Iron', .16, .45, .2, .05, 6), paint('Inside', .10, .8), paint('Steel', .55, .28, .9)
    lining = paint('Lining', .30, .9)
    w, d, h, t = 4.4, 3.6, 5.2, .42
    # the box: back, sides, top, bottom
    box((w, t, h), iron, (0, d/2-t/2, h/2), bevel=.05)
    for s in (-1, 1):
        box((t, d, h), iron, (s*(w/2-t/2), 0, h/2), bevel=.05)
    for z in (t/2, h-t/2):
        box((w, d, t), iron, (0, 0, z), bevel=.05)
    box((w-2*t, .05, h-2*t), lining, (0, d/2-t-.03, h/2))
    box((w-2*t, d-t-.4, .08), steel, (0, .1, 2.35), bevel=.01)          # a shelf
    for s in (-1, 1):
        box((.5, d-.3, .22), dark, (s*(w/2-.4), 0, -.11), bevel=.03)
    # the money on the floor of it and on the shelf
    rnd = random.Random(4)
    for x in (-.86, .80):
        for k in range(9 if x < 0 else 6):
            bundle((x+rnd.gauss(0, .02), -.75+rnd.gauss(0, .03), t+.145*k), rnd.gauss(0, .035), seed=k+(20 if x < 0 else 40))
    for x in (-.86, .80):
        for k in range(12):
            bundle((x+rnd.gauss(0, .02), .25+rnd.gauss(0, .03), t+.145*k), rnd.gauss(0, .03), seed=k+60)
    for k in range(4):
        bundle((-.8+rnd.gauss(0, .03), -.7, 2.40+.145*k), rnd.gauss(0, .05), seed=k+80)
    for i, (x, y) in enumerate(((.55, -.7), (.98, -.55), (1.38, -.8))):   # ledgers
        box((.30, 1.5, 1.45-.12*i), paint(f'Cloth {i}', (.12, .34, .2)[i], .85), (x, y+.35, 2.40+.72-.06*i), (0, (.0, .02, -.03)[i], 0), bevel=.03)
    # the door swings to the left, its bolts out
    door = group((-w/2, -d/2, 0), (0, 0, radians(-112)))
    box((w, .5, h-.1), iron, (w/2, -.25+.0, h/2), parent=door, bevel=.06)
    box((w-1.0, .16, h-1.1), paint('Plate', .24, .4, .4), (w/2, .08, h/2), parent=door, bevel=.03)
    for z in (1.1, 2.6, 4.1):
        lathe([(0, 0), (.13, 0), (.13, .5), (.10, .54), (0, .54)], steel, (w-.12, -.22, z), (0, pi/2, 0), door)
    for x, z in ((.75, .8), (w-.75, .8), (.75, h-.8), (w-.75, h-.8)):
        lathe([(0, 0), (.09, 0), (.07, .06), (0, .06)], steel, (x, .16, z), (-pi/2, 0, 0), door)
    box((2.2, .1, .22), steel, (w/2, .2, 2.6), parent=door, bevel=.03)
    box((.22, .1, 2.6), steel, (w/2, .2, 2.6), parent=door, bevel=.03)
    # some of it is already on the floor
    bundle((1.1, -3.0, -.22), .5, seed=101)
    bundle((1.35, -2.85, -.08), -.25, seed=102)
    bundle((2.55, -2.5, -.22), -.7, seed=103)
    box((30, 30, .1), paint('Floor', .55, .9, 0, .08, 3), (0, 0, -.27), bevel=0)
    lamp((5.5, -9, 9), (0, -.5, 2), 1500, 1.6)
    lamp((-7, -8, 5), (0, 0, 2), 130, 5)
    camera((5.4, -13.2, 5.6), (-.95, -.6, 2.15), 58)


def boss():
    """Lieutenants: three men behind a table, dividing the week's money under one lamp."""
    from men import hand, man
    a, ends, flesh = man((0, .02, 0), 0, cloth=.045, felt=.05, tall=1.0, wide=1.06, look=(.02, .0), tilt=(.07, .02), jaw=1.1, heavy=.4, tie=.25,
                         arms=(((.300, -.02, 1.150), (.225, -.265, 1.015)), ((.300, -.02, 1.150), (.215, -.275, 1.010))), seed=1)
    for (elbow, wrist), s in zip(ends, (-1, 1)):
        hand(flesh, a, (wrist[0]*.98, wrist[1]-.008, wrist[2]-.004), (radians(-66), 0, s*.25), .32, s)
    man((-.50, .36, 0), .40, cloth=.10, felt=.13, tall=1.035, wide=.97, look=(.02, .10), tilt=(.08, -.06), jaw=.92, nose=1.15, tie=.05, seed=2)
    man((.50, .38, 0), -.40, cloth=.028, felt=.03, tall=1.0, wide=1.10, look=(.02, -.12), tilt=(.09, .05), jaw=1.15, nose=1.1, heavy=.7, tie=.45, seed=3)
    box((2.2, 1.05, .05), paint('Table', .20, .45, 0, .1, 9), (0, -.62, .955), bevel=.006)
    cash = group((0, 0, .982))
    cash.scale = (.1, .1, .1)
    rnd = random.Random(8)
    for x, y, many, turn in ((-5.4, -6.4, 6, .10), (-3.6, -6.7, 8, -.06), (-4.6, -5.4, 5, .2), (3.7, -6.6, 7, -.12), (5.5, -6.2, 5, .16), (4.4, -5.3, 4, -.3), (-.95, -5.2, 3, .1), (1.0, -5.0, 2, -.15)):
        for k in range(many):
            bundle((x+rnd.gauss(0, .03), y+rnd.gauss(0, .03), .145*k), turn+rnd.gauss(0, .05), parent=cash, seed=int(x*10+90+k))
    for x, y, turn in ((-1.6, -7.9, .5), (.4, -8.3, -.3), (1.9, -7.7, .9)):
        bundle((x, y, 0), turn, parent=cash, seed=int(x*10+300))
    box((8, .1, 6), paint('Wall', .42, .95), (0, 1.75, 2), bevel=0)
    lamp((-.55, -.95, 2.55), (0, -.3, 1), 46, .16)
    lamp((-1.5, -3.2, 1.35), (0, 0, 1.5), 26, 1.4)
    lamp((0, .9, 2.9), (0, 1.75, 1.6), 26, .3)
    camera((.0, -3.35, 1.60), (0, 0, 1.40), 88)


def shop():
    """Fronts: a tailor's at night, shut, with a light on upstairs and a car at the kerb."""
    import bpy
    from men import egg, melt
    import bmesh
    brick, stone = paint('Brick', .26, .95, 0, .5, 26), paint('Stone', .42, .9, 0, .15, 8)
    wood, dark = paint('Shopfront', .045, .35), paint('Dark', .012, .8)
    glass, warm, dim = paint('Black glass', .02, .06), glow('Upstairs', 5), glow('Shop', 1.5)

    def wall(x0, x1, z0, z1, mat=brick, y=0., t=.3, **kw):
        return box((x1-x0, t, z1-z0), mat, ((x0+x1)/2, y+t/2, (z0+z1)/2), **kw)

    # the wall round its openings
    COUNT[0] += 1
    sills, tops = 4.55, 6.45
    wins = (-2.35, 0, 2.35)
    kw = dict(own=False, bevel=0)
    wall(-6, 6, 3.6, sills, **kw)
    wall(-6, 6, tops, 7.5, **kw)
    edges = [-6]+[e for x in wins for e in (x-.55, x+.55)]+[6]
    for a, b in zip(edges[::2], edges[1::2]):
        wall(a, b, sills, tops, **kw)
    wall(-6, -3.55, 0, 3.6, **kw)
    wall(3.55, 6, 0, 3.6, **kw)
    # upstairs: sashes, sills and stone heads; one is lit, with a man standing in it
    for i, x in enumerate(wins):
        wall(x-.72, x+.72, sills-.16, sills, stone, -.12, .3, bevel=.02)
        wall(x-.72, x+.72, tops, tops+.26, stone, -.05, .2, bevel=.02)
        lit = i == 1
        box((1.1, .02, tops-sills), warm if lit else glass, (x, .24, (sills+tops)/2), bevel=0)
        for z in (sills+.05, (sills+tops)/2, tops-.05):
            box((1.1, .08, .08), wood, (x, .14, z), bevel=.005)
        for u in (-.51, .51, 0):
            box((.07 if u else .035, .08, tops-sills), wood, (x+u, .14, (sills+tops)/2), bevel=.005)
        if lit:
            b = bmesh.new()
            egg(b, (.24, .1, .62), (.14, .2, sills+.35))
            egg(b, (.10, .1, .13), (.14, .2, sills+1.12))
            egg(b, (.19, .1, .025), (.14, .2, sills+1.20))
            egg(b, (.10, .1, .09), (.14, .2, sills+1.26))
            melt(b, dark, .02, 2, None)
        else:
            box((1.1, .02, .9), paint('Blind', .30, .9), (x, .20, tops-.45), bevel=0)
    for z, h, out in ((7.5, .22, .30), (7.72, .16, .42), (3.72, .14, .12)):
        wall(-6, 6, z, z+h, stone, -out, .3+out, bevel=.02)
    # the shopfront: pilasters, the board with its name, the big window over its panelled base
    for x in (-3.42, .72, 3.42):
        wall(x-.13, x+.13, 0, 2.95, wood, -.10, .3, bevel=.02)
    wall(-3.55, 3.55, 2.95, 3.62, wood, -.14, .4, bevel=.03)
    sign('TAILOR', .62, glow('Sign', .9), (0, -.155, 3.06))
    wall(-3.3, .6, 0, .62, wood, 0, .2, bevel=.02)
    for i in range(3):
        wall(-3.12+1.28*i, -2.02+1.28*i, .12, .50, paint('Panel', .07, .4), -.03, .04, bevel=.015)
    wall(-3.3, .6, .62, .70, stone, -.08, .3, bevel=.01)
    box((3.9, .02, 2.3), dim, (-1.35, 1.25, 1.8), bevel=0)
    wall(-3.3, .6, .50, .66, paint('Boards', .3, .7), .1, 1.2, bevel=0)
    for x in (-1.98, -.70):
        box((.05, .06, 2.25), wood, (x, .02, 1.82), bevel=.005)
    box((3.9, .06, .06), wood, (-1.35, .02, 2.45), bevel=.005)
    # coats on their stands
    for x, g in ((-2.65, .05), (-1.34, .16), (-.05, .035)):
        cloth = paint(f'Coat {g}', g, .9)
        lathe([(.30, .62), (.27, .9), (.215, 1.28), (.25, 1.6), (.255, 1.76), (.18, 1.86), (.07, 1.90), (.06, 2.0), (0, 2.02)], cloth, (x, .55, .28), n=32).scale = (1, .62, 1)
    # the door stands back, with a blind down behind its glass
    wall(.85, 3.29, 2.55, 2.95, wood, .0, .25, bevel=.01)
    box((1.12, .06, 2.45), wood, (1.50, .75, 1.22), bevel=.01)
    box((.80, .02, 1.35), paint('Blind', .30, .9), (1.50, .71, 1.60), bevel=0)
    box((.10, .75, 2.55), wood, (2.12, .38, 1.27), bevel=.01)
    box((1.05, .06, 2.45), paint('Side door', .07, .5), (2.72, .10, 1.22), bevel=.01)
    for x in (2.48, 2.96):
        for z, h in ((.65, .8), (1.75, 1.0)):
            box((.34, .03, h), paint('Panel', .07, .4), (x, .065, z), bevel=.012)
    lathe([(0, 0), (.04, 0), (.05, .05), (0, .07)], paint('Brass', .6, .3, .9), (3.12, .06, 1.1), (pi/2, 0, 0))
    # pavement, kerb and road
    box((14, 3.0, .16), paint('Flags', .34, .9, 0, .08, 4), (0, -1.5, -.08), bevel=0)
    for i in range(-5, 6):
        box((.02, 3.0, .01), dark, (i*1.25, -1.5, .001), bevel=0, own=False)
    box((14, .18, .2), stone, (0, -3.05, -.09), bevel=.02)
    box((30, 14, .1), paint('Road', .10, .35, 0, .25, 3), (0, -9.5, -.22), bevel=0)
    # the lamp on the pavement
    iron = paint('Lamp iron', .02, .5)
    lathe([(.17, 0), (.17, .5), (.10, .62), (.075, .8), (.055, 3.6), (.09, 3.66), (.05, 3.72), (.05, 3.9)], iron, (-4.25, -2.7, 0), n=24)
    lathe([(.09, 3.9), (.19, 4.42), (.19, 4.45)], glow('Street lamp', 9), (-4.25, -2.7, 0), n=8)
    lathe([(.24, 4.45), (.10, 4.66), (.03, 4.70), (0, 4.8)], iron, (-4.25, -2.7, 0), n=8)
    car((1.45, -4.15, -.17), radians(90), 'sedan')
    lamp((-4.25, -2.9, 4.3), (0, -.2, 1.5), 330, .25)
    lamp((-1.35, .6, 2.6), (-1.35, .5, 0), 45, 1.2)
    lamp((-9, -14, 9), (0, 0, 3), 900, 4)
    lamp((3.5, -7.5, 5.5), (1.8, -4, .3), 260, 1.5)
    camera((-5.4, -15.5, 1.75), (-.30, 0, 3.0), 58)


def glow(name, power):
    import bpy
    m = bpy.data.materials.get(name)
    if not m:
        m = paint(name, .8)
        b = m.node_tree.nodes['Principled BSDF']
        b.inputs['Emission Color'].default_value, b.inputs['Emission Strength'].default_value = (1, 1, 1, 1), power
    return m


def sign(words, size, mat, at):
    import bpy
    c = bpy.data.curves.new('Sign', 'FONT')
    c.body, c.size, c.align_x, c.extrude, c.space_character = words, size, 'CENTER', .012, 1.35
    c.materials.append(mat)
    o = bpy.data.objects.new('Sign', c)
    bpy.context.scene.collection.objects.link(o)
    o.location, o.rotation_euler = at, (pi/2, 0, 0)
    COUNT[0] += 1
    o.pass_index = COUNT[0]


def car(at, turn, name):
    """One of the street's own cars (vehicles/coachwork.py)."""
    import bpy
    sys.path.insert(0, str(next(HERE.parent.glob('*/coachwork.py')).parent))
    import render as motor
    import coachwork
    before = set(bpy.data.objects)
    motor.motor_paints()
    motor.chassis = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(motor.chassis)
    coachwork.build(motor, name, motor.paint(name, (.012, .012, .014), .16, .3), 'A')
    motor.chassis.location, motor.chassis.rotation_euler.z = at, turn
    COUNT[0] += 1
    for o in set(bpy.data.objects)-before:
        o.pass_index = COUNT[0]


def tools_of_the_trade():
    """Jobs: a pistol, a few rounds, what the work pays and a glass of whisky."""
    import pistol
    os.environ.pop(pistol.PRIVATE, None)            # our own model, never the private one
    table()
    g = group((-.15, -.15, .125), (radians(-90), 0, radians(24)))
    g.scale = (.01, .01, .01)
    before = set(bpy.data.objects)
    pistol.build(g)
    COUNT[0] += 1
    for o in set(bpy.data.objects)-before:
        o.pass_index = COUNT[0]
    # a magazine and loose rounds
    brass, lead, steel = paint('Brass', .55, .28, .9), paint('Lead', .32, .4, .8), paint('Steel', .30, .3, .9)
    for x, y, a in ((.95, -.98, .4), (1.18, -.80, .9), (1.30, -1.12, -.2), (.60, -1.12, 2.2)):
        r = group((x, y, .058), (pi/2, 0, a))
        lathe([(0, 0), (.058, 0), (.058, .012), (.050, .018), (.050, .025), (.058, .03), (.057, .225), (0, .225)], brass, parent=r, n=32)
        lathe([(.056, .225), (.054, .27), (.042, .315), (.020, .338), (0, .342)], lead, parent=r, n=32)
    for k in range(5):
        bundle((-1.05+.02*k, 1.62, .145*k), .28+(.05, -.03, .02, -.06, .04)[k], seed=k+7)
    for k in range(3):
        bundle((.62, 1.92+.02*k, .145*k), -.16+(.03, -.05, .08)[k], seed=k+17)
    # a glass with two fingers of whisky
    whisky(1.42, .72)
    lamp((-4.2, 3.4, 5.2), (0, 0, 0), 520, .7)
    lamp((1.5, -7, 3.2), (0, .5, .3), 190, 2.5)
    camera((.5, -6.2, 5.0), (.02, .30, .16), 73)


def table():
    box((40, 40, .2), paint('Desk', .16, .42, 0, .06, 2.5), (0, 0, -.1), bevel=0)


def whisky(x, y):
    from book_kit import clear
    g = group((x, y, 0))
    lathe([(0, 0), (.36, 0), (.385, .03), (.40, .92), (.375, .92), (.355, .16), (0, .14)], clear('Glass', 1.45), parent=g, n=16)
    lathe([(0, .15), (.352, .165), (.361, .40), (0, .40)], paint('Whisky', .10, .08), parent=g, n=16)


def accounts():
    """Which job?: the books open under the lamp, the week's money counted out beside them."""
    table()
    book = group((-.35, -.20, 0), (0, 0, radians(12)))
    cover, leaf = paint('Buckram', .05, .7), paint('Page', .80, .9)
    box((4.3, 2.75, .05), cover, (0, 0, .025), parent=book, bevel=.015)
    page = ledger_page()
    for s in (-1, 1):
        n, v, f = 28, [], []
        lift = lambda t: .05+.20*(1-(1-min(1, t*3.2))**2)*(1-.45*t)
        for j in (0, 1):
            for k in range(n+1):
                t = k/n
                v.append((s*2.02*t, (-1.28, 1.28)[j], lift(t)))
        for j in (0, 1):
            for k in range(n+1):
                v.append((s*2.02*k/n, (-1.28, 1.28)[j], .05))
        m = n+1
        for k in range(n):
            f += [(k, k+1, m+k+1, m+k), (2*m+k, k, k+1, 2*m+k+1)[::1], (3*m+k, m+k, m+k+1, 3*m+k+1)]
        f.append((n, m+n, 3*m+n, 2*m+n))
        mesh = bpy.data.meshes.new('Leaves')
        mesh.from_pydata(v, [], f)
        uv = mesh.uv_layers.new()
        for poly in mesh.polygons:
            top = poly.index % 3 == 0 and poly.index < 3*n
            for li, vi in zip(poly.loop_indices, poly.vertices):
                x, y, _ = v[vi]
                uv.data[li].uv = ((x*s/2.02 if s > 0 else 1-x*s/2.02), (y+1.28)/2.56) if top else (.004, .004)
        add(mesh, page, parent=book)
    # a pen across the page
    pen = group((.75, -.35, .27), (pi/2-.06, 0, radians(-52)))
    black, gilt = paint('Ebonite', .015, .18), paint('Gilt', .72, .3, .8)
    lathe([(0, -.72), (.045, -.70), (.062, -.55), (.064, .12)], black, parent=pen, n=32)
    lathe([(.066, .02), (.067, .07)], gilt, parent=pen, n=32)
    lathe([(.056, .12), (.050, .34), (.030, .38), (0, .385)], black, parent=pen, n=32)
    box((.055, .012, .24), gilt, (0, .016, .46), parent=pen, bevel=.004)
    # the count: stacks in rows, two columns of coin
    for i, (x, y, many, turn) in enumerate(((-1.75, 2.05, 9, .10), (.05, 2.28, 7, .02), (1.85, 1.95, 4, -.12))):
        rnd = random.Random(i+3)
        for k in range(many):
            bundle((x+rnd.gauss(0, .025), y+rnd.gauss(0, .025), .145*k), turn+rnd.gauss(0, .04), seed=i*20+k)
    bundle((2.55, .55, 0), 1.25, seed=77)
    silver = paint('Silver', .62, .3, .9)
    for x, y, many in ((2.35, -.55, 9), (2.72, -.72, 6), (2.42, -.95, 3)):
        rnd = random.Random(int(x*100))
        for k in range(many):
            lathe([(0, 0), (.152, 0), (.155, .004), (.155, .020), (.152, .024), (.132, .024), (.130, .020), (0, .020)], silver, (x+rnd.gauss(0, .006), y+rnd.gauss(0, .006), .025*k), n=40)
    # spectacles folded on the left page
    wire = paint('Wire', .25, .3, .9)
    s = group((-1.55, -.55, .285), (0, radians(4), radians(28)))
    for x in (-.27, .27):
        tube([(x+.215*cos(tau*i/14), .215*sin(tau*i/14)*.92, 0) for i in range(17)], .013, wire, parent=s, own=False)
    tube([(-.06, .04, 0), (-.03, .09, .02), (.03, .09, .02), (.06, .04, 0)], .013, wire, parent=s, own=False)
    for x in (-1, 1):
        tube([(x*.485, .02, 0), (x*.50, .03, -.02), (x*.35, .30, -.01), (-x*.30, .46, .0), (-x*.42, .42, .0)], .011, wire, parent=s, own=False)
    lamp((-3.4, 3.6, 4.6), (0, .2, 0), 420, .6)
    lamp((1.5, -8, 3.0), (0, 1, .4), 230, 2.5)
    camera((.35, -7.6, 6.4), (.02, .50, .20), 60)


def ledger_page():
    """Ruled paper with a column of entries and one of figures: only pen strokes, nothing to read."""
    m = bpy.data.materials.get('Ledger')
    if m:
        return m
    import numpy as np
    w, h = 420, 520
    a = np.full((h, w), .82)
    rnd = np.random.default_rng(5)
    a[:, [66, 300, 304, 372]] = .45
    for r in range(17):
        y = h-60-r*26
        a[y] = .62
        if r > 14:
            continue
        x = 78
        while x < 78+rnd.integers(90, 200):          # a word is a wavy line
            long = rnd.integers(18, 46)
            t = np.arange(long)
            up = 4+3.2*np.sin(t*1.15+rnd.uniform(0, 6))+(rnd.random() < .5)*4*np.exp(-((t-4)/3)**2)
            for k, u in zip(t, up):
                a[y+int(u):y+int(u)+3, x+k] = .16
            x += long+9
        for x0 in (312, 330, 348):
            t = np.arange(12)
            for k, u in zip(t, 5+4*np.sin(t*.9+rnd.uniform(0, 6))):
                a[y+int(u):y+int(u)+3, x0+k] = .16
    a[:4, :4] = .74
    img = bpy.data.images.new('Ledger', w, h)
    img.pixels = np.stack([a, a, a, np.ones_like(a)], -1).astype('f4').ravel()
    m = bpy.data.materials.new('Ledger')
    m.use_nodes = True
    tex = m.node_tree.nodes.new('ShaderNodeTexImage')
    tex.image = img
    m.node_tree.links.new(tex.outputs[0], m.node_tree.nodes['Principled BSDF'].inputs['Base Color'])
    m.node_tree.nodes['Principled BSDF'].inputs['Roughness'].default_value = .9
    return m


def flatten(photo):
    """The grey, the cover, the way each surface faces, its distance and which thing it is, as plain arrays."""
    import numpy as np
    import OpenImageIO as oiio
    f = oiio.ImageInput.open(str(photo))
    layers, part = {}, 0
    while f.seek_subimage(part, 0):
        px = f.read_image(part, 0, 0, f.spec().nchannels, 'float')
        for i, name in enumerate(f.spec().channelnames):
            layers[name.split('.', 1)[1]] = px[..., i]
        part += 1
    f.close()
    np.savez_compressed(photo.with_suffix('.npz'), grey=layers['Combined.R'], cover=layers['Combined.A'], depth=layers['Depth.Z'],
                        normal=np.stack([layers[f'Normal.{c}'] for c in 'XYZ'], -1), thing=layers['Object Index.X'])
    photo.unlink()


SCENES = {'fronts': shop, 'raids': safe, 'jobs': tools_of_the_trade, 'choosing': accounts, 'leaders': boss}


def main():
    args = sys.argv[sys.argv.index('--')+1:]
    out = Path(args[0]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    for name in args[1:] or SCENES:
        s = start()
        SCENES[name]()
        if hasattr(s.render.image_settings, 'media_type'):
            s.render.image_settings.media_type = 'MULTI_LAYER_IMAGE'
        s.render.image_settings.file_format = 'OPEN_EXR_MULTILAYER'
        s.render.image_settings.color_depth = '32'
        photo = out/f'{name}.exr'
        s.render.filepath = str(photo)
        bpy.ops.render.render(write_still=True)
        flatten(photo)


main()
