# SPDX-License-Identifier: GPL-3.0-or-later
"""Scenes for the side tabs, the Gangs page, the graph keys, the prisoners' and rivals' rails
and the newspaper's seals."""
from functools import partial
from math import cos, pi, sin

import bpy
from mathutils import Vector
import numpy as np

import key_models as k
from key_models import ball, cord, curve, fuse, ink, loft, mesh, plate
import order_models as o
import lieutenant as cast
import tab_profile
from lieutenant import Dress, Look, underboss
from order_models import arm, at, blob, box, halo, hand, look, person, shape, stroke, trouser, wall, wide
from scenes_boxes import cap, dollar, round_plate, spike
from scenes_city import STEEL, clenched, revolver, streets

SKIN, WHITE = o.SKIN, o.WHITE
GANG = {'red': '#d8281a', 'green': '#22a83c', 'blue': '#2f62d0', 'gold': '#f0941c', 'white': '#f6f0e0'}


def flat_cap(root, colour):
    cloth = ink(colour, .85)
    loft([(.36, 0, .02, 1.06, 1.08), (.62, 0, -.02, 1.20, 1.30), (.95, 0, .0, 1.18, 1.24), (1.22, 0, .06, .86, .92), (1.34, 0, .1, .4, .5)], cloth, root,
         line=wide(.45))
    ball((0, -1.12, .46), (.80, .52, .12), cloth, root, line=wide(.3))


# --- the edge of the spread ------------------------------------------------

def caller(colour):
    """A rival boss on the telephone; his hatband names the gang."""
    wall('#8c7352')
    halo(-7, 4, 14, '#d8b45c', 15.9, .9)
    cast.light()
    band = GANG[colour]
    look = Look(flesh='#dda37a', lid='#b97c5a', locks='#2c2220', gaze=-1.2, jaw=1.06, frown=1.2, smile=-.6)
    _, root, _, cloth = cast.figure((1.2, 0, -.6), 1.0, look, Dress('#3a3a42', '#484852', silk=band, chalk='#6c6c78'), '#2c2c33', band, turn=0, face=15)
    linen = ink('#fbf6ea', .8, glow=.15)
    cast.sides(cloth, root, (1,))
    raised = [(-5.0, 1.0, -3.2), (-6.9, .9, -3.1), (-8.2, -.6, -6.4), (-8.4, -3.4, -8.4), (-7.6, -5.6, -4.4), (-6.5, -6.2, .4)]
    cast.sleeve(raised, cast.girth, cloth, root, .9)
    cast.cuff(raised, linen, root)
    # The receiver lies along the cheek: one cup at the ear, the other before the mouth.
    black = ink('#1b1b21', .25)
    grip = curve([(-5.2, -3.4, 7.6), (-6.1, -5.0, 5.6), (-5.2, -6.4, 3.0), (-3.2, -6.8, 1.9)], 8)
    cord(grip, .62, black, root, line=wide(.35))
    for a, b in ((grip[0], Vector((-3.9, -2.4, 7.9))), (grip[-1], Vector((-1.7, -5.8, 2.7)))):
        cord([a, a.lerp(b, .5), b], lambda t: .8+.75*t, black, root, line=wide(.35), n=24)
    hand((-6.0, -6.6, 2.7), 1.22, (180, -72, 0), skin=look.palm, curl=(.55, .6, .65, .7), thumb=(30, .5), spread=4, cuff=None, flip=-1, line=.5, parent=root)


def aside(colour):
    """The same boss before he is called: in profile, his collar up, with the gang's colour on his hat and scarf."""
    wall('#8c6248')
    halo(-9, -11, 17, '#e0b83c', 15.9, 1.)
    halo(9, 14, 13, '#6e3a26', 15.8, .8)
    cast.light()
    band = GANG[colour]
    man = at(8.2, 0, -6.4, .168, (0, -3, 0))
    tab_profile.head(man, -1, '#dda37a', '#2c2220', '#34343c', band, build=1.2, beard=.45, bow=True, nose=.98, smile=-.5)
    for part in man.children:
        if max(part.dimensions) > 60:
            k.outline(part, wide(.34))
    neck = at(2.4, 0, 3.7, 1)
    coat = cast.wool('#2f2f36', chalk='')
    loft([(-24, 7.5, 1, 14.5, 7.5), (-16, 7.5, 1, 13.4, 7.5), (-12.6, 8.2, 1, 10.6, 6.6), (-10.4, 8.8, 1, 7.6, 5.6), (-8.8, 9.2, 1, 5.6, 4.8)], coat, neck, line=wide(.45), n=64)
    # A knotted scarf: round the neck, lower in front, one end down the coat.
    silk = ink(band, .6, glow=.06)

    def folds(x, y, z):
        return 0, -.18*np.sin(2.6*z+.9*x), .16*np.sin(3.4*y+1.3*x)
    wrap = cord([(7.6+5.7*cos(t), .4+5.0*sin(t), -9.4+2.0*cos(t)) for t in (2*pi*i/60 for i in range(60))], 1.45, silk, neck, closed=True, line=0, n=20)
    tail = cord(curve([(3.6, -4.6, -9.8), (.6, -5.8, -12.2), (-2.4, -6.4, -15.4), (-4.4, -6.6, -19.5)], 10), lambda t: 1.25+.75*t, silk, neck, line=0, n=20)
    for part in (wrap, tail):
        cast.carve(part, folds)
        k.outline(part, wide(.4))
    # The collar stands up behind the scarf and falls open in front.
    for points in ([(14.6, -4.0, -4.6), (10.4, -5.6, -5.8), (5.8, -6.6, -10.4), (2.0, -6.8, -14.6), (4.6, -6.8, -17.0), (9.6, -6.4, -12.4), (15.4, -4.4, -9.8)],
                   [(4.6, -2.6, -7.6), (1.0, -3.4, -8.6), (-1.6, -3.8, -10.6), (-5.6, -4.2, -15.0), (-6.6, -4.4, -21), (-1.0, -4.6, -16.0), (3.0, -4.2, -11.2)]):
        n = len(points)
        edge = mesh([*points, *((x, y+.7, z) for x, y, z in points)], [tuple(range(n)), tuple(range(n, 2*n)), *((i, (i+1) % n, (i+1) % n+n, i+n) for i in range(n))], coat, neck,
                    line=wide(.4), bevel=.25)
        cast.stripe(edge, [.5]*len(edge.data.vertices))


def snitch(colour):
    """An informer in a call box, with the gang's colour on the notice."""
    wall('#4a2a1c')
    box(-30, -7.0, -30, 30, 14, '#2f6a70', 1, .1)
    box(-4.4, 5.0, -8, 12.6, 13, GANG[colour], 1, .3, .4, glow=.2)
    box(-2.6, 3.2, 4.4, 10.6, 12.4, '#f6efd8', .6, .1, .2, glow=.25)
    for z in (9.0, 7.2, 5.6):
        box(-1.6, 2.2, z-.35, z+.3, 12.0, '#6a5a48', .3, 0)
    coat = '#7a5640'
    root = person((-2.4, 0, 4.4), 3.6, coat, shirt='#d8d0bc', tie=GANG[colour], turn=(4, 0, 66), skin='#d8a078')
    flat_cap(root, '#8d8a80')
    for s in (-1, 1):
        trouser(root, [(s*.8, 0, -5), (s*.95, 0, -9)], '#4a3428', 1.15, .9)
    black, brass = ink('#1a1a20', .3), ink('#e0b04c', .3, .3)
    box(5.4, 10.4, -6, 8.4, -2, black, 4, .6, .5)
    for x in (6.8, 9.0):
        round_plate(x, 5.6, 1.05, -2.6, brass, .6, .2, .25)
    cord([(5.4, -4, 2.0), (3.0, -6, 1.8)], .55, brass, None, line=wide(.3))
    loft([(0, 0, 0, .9, .9), (1.6, 0, 0, 1.6, 1.6)], black, at(3.2, -6, 1.8, 1, (0, -84, 0)), line=wide(.4))
    # The mouthpiece stays on the box. Seat the separate earpiece on the
    # near ear, with its handle and the raised wrist behind the jaw.
    cord([(-4.2, -3.8, 4.1), (-4.7, -5.4, 4.1)], 1.58, black, None, line=wide(.4))
    cord(curve([(-4.7, -5.4, 4.1), (-5.3, -6, 2.0), (-5.5, -6, -.3)], 6), .78, black, None, line=wide(.35))
    arm(None, [(-4.4, -4, -2.6), (-6.4, -7, -7.0), (-5.5, -7, .2)], '#8a6248', r=1.9, tip=1.35, fist=1.4)


# --- stances ---------------------------------------------------------------

def handclasp():
    wall('#1c3f8c')
    halo(0, 0, 18, '#4f94d8', 15.9, 1.)
    left, right = ink('#e2ab78', .6, glow=.22), ink('#c98a5c', .6, glow=.2)
    # Two angled sleeves frame the clasp. The light hand crosses the
    # palm, the far fingers curl up under it, and the thumb hooks over.
    for side, cloth in ((-1, '#1c3048'), (1, '#603527')):
        shape([(side*x, z) for x, z in ((6, 4), (13, 9), (19, -1), (11, -6))],
              0, '#fff4df', 5, .5, .55)
        shape([(side*x, z) for x, z in ((8, 7), (20, 15), (21, -2), (14, -7))],
              -2, cloth, 6, .65, .6)
        blob((side*14, -6, -2), .9, '#ffd388', line=.3)
    shape([(7, 4.8), (1, 6), (-8, -1), (-4, -6), (2, -8), (10.5, -2)],
          -2, right, 4, .8, .55)
    shape([(-10.5, -2), (-7, 4.8), (-2, 6.1), (6, 1), (4, -4), (-3, -7)],
          -5, left, 4, .85, .55)
    for i in range(4):
        x, z = 3.7-i*1.45, 1.5-i*2
        stroke([(x-2, -5.9, z+1.3), (x, -6.2, z), (x+3.5, -6.4, z-2.7)],
               1.36, left, line=.45)
        blob((x+3.5, -6.4, z-2.7), 1.36, left, line=.4)
        x, z = -7+i*2.1, -4.3-i*1.35
        stroke([(x, -7, z), (x+1.7, -7.5, z+2.1)], 1.27, right, line=.45)
        blob((x+1.7, -7.5, z+2.1), 1.27, right, line=.4)
    stroke([(7, -4, 3.3), (2, -7.4, 5.3), (-2.9, -8, 1.7)],
           lambda t: 2.05-.45*t, right, line=.55, soft=6)
    blob((-2.9, -8, 1.7), 1.6, right, line=.45)


def _feathers(root, points, white, r=1.5):
    for (x, z, x1, z1) in points:
        a, b = Vector((x, 0, z)), Vector((x1, 0, z1))
        cord([a+(b-a)*t/8 for t in range(9)], lambda t: r*(.55+.75*sin(pi*min(1, .25+t*.72))), white, root, line=wide(.4))


def peace():
    wall('#5fa8d8')
    halo(6, 6, 18, '#d6eef8', 15.9, .95)
    white, shade = ink('#fffdf6', .6, glow=.32), ink('#dfe6ea', .6, glow=.25)
    root = at(0, 0, 0, 1)
    far = at(1.6, 4, 1.4, 1)
    _feathers(far, [(0, 0, 5.4, 11.6), (1.6, -.4, 8.6, 9.6), (2.8, -1.2, 11.2, 7.0), (3.4, -2.2, 12.4, 4.0)], shade)
    _feathers(root, [(3.4, -3.0, 12.6, -5.4), (3.2, -3.8, 11.6, -8.0), (2.6, -4.4, 9.4, -10.2)], white, 1.4)
    fuse([loft([(-7.0, 0, -.4, .8, .8), (-4.4, 0, -.6, 3.0, 3.0), (0, 0, -2.2, 3.7, 3.6), (4.2, 0, -3.6, 2.6, 2.4), (6.4, 0, -4.2, 1.2, 1.1)], white, axis='x', line=0),
          ball((-7.8, 0, 2.0), (3.1, 2.7, 2.9), white, line=0)], .25, white, None, line=wide(.5))
    loft([(-13.0, 0, 1.4, .1, .1), (-10.4, 0, 1.8, .8, .8)], ink('#f0a03c', .5), None, axis='x', line=wide(.35))
    blob((-8.6, -2.5, 2.8), .62, '#1c1c24')
    near = at(-1.6, -4, -.6, 1)
    _feathers(near, [(0, 0, -7.4, 13.4), (1.0, -.2, -3.6, 14.4), (2.0, -.6, .4, 13.6), (3.0, -1.2, 4.0, 11.6)], white, 1.7)
    stroke([(-12.4, -2, .6), (-14.0, -2.4, -2.0), (-13.2, -2.4, -4.8)], .35, '#5a7a34')
    for x, z in ((-14.6, -1.2), (-13.0, -2.6), (-14.4, -4.0), (-12.2, -4.6)):
        blob((x, -2.6, z), (1.0, .5, .6), '#5f9a3c', line=.25)


def truce():
    wall('#e8b820', glow=.15)
    halo(-4, 6, 18, '#fff08c', 15.9, .9)
    revolver((-1.2, 0, .6), 1.85, (0, 0, 0), line=.7).scale.x = -1.85
    red = ink('#d8201a', .4, glow=.2)
    for a, y in ((42, -8), (-42, -9.6)):
        slab = at(0, y, 0, 1, (0, a, 0))
        plate([(-14.4, -1.9), (14.4, -1.9), (14.4, 1.9), (-14.4, 1.9)], 0, 1.6, red, slab, .5, line=wide(.8))


def hostile():
    wall('#6e120c')
    halo(0, 2, 18, '#f0641c', 15.9, 1.)
    root = at(-.4, 0, -.6, .92, (0, 12, 0))
    clenched(root, ink('#d89a68', .6, glow=.2), ink('#e8b484', .6, glow=.22))
    loft([(-19, .8, 0, 7.6, 7), (-12.6, .8, 0, 7.0, 6.6)], ink('#fbf6ea', .8, glow=.25), root, line=wide(.6))


def _fireball(low, high, *stops):
    """Fire seen through smoke: the ramp runs up from `low` to `high`, cools towards the sides and is torn by a noise."""
    mat = bpy.data.materials.new('Fireball')
    mat.use_nodes = True
    tree = mat.node_tree
    shader, link = tree.nodes['Principled BSDF'], tree.links.new
    where, axes, noise, ramp = (tree.nodes.new(n) for n in ('ShaderNodeNewGeometry', 'ShaderNodeSeparateXYZ', 'ShaderNodeTexNoise', 'ShaderNodeValToRGB'))
    noise.inputs['Scale'].default_value, noise.inputs['Detail'].default_value = .34, 3
    link(where.outputs['Position'], axes.inputs[0])
    link(where.outputs['Position'], noise.inputs['Vector'])

    def sum_(a, factor, plus):
        node = tree.nodes.new('ShaderNodeMath')
        node.operation = 'MULTIPLY_ADD'
        link(a, node.inputs[0])
        node.inputs[1].default_value = factor
        if isinstance(plus, float):
            node.inputs[2].default_value = plus
        else:
            link(plus, node.inputs[2])
        return node.outputs[0]
    side = tree.nodes.new('ShaderNodeMath')
    side.operation = 'ABSOLUTE'
    link(axes.outputs['X'], side.inputs[0])
    heat = sum_(axes.outputs['Z'], 1/(high-low), -low/(high-low)-.38)
    link(sum_(side.outputs[0], -.030, sum_(noise.outputs['Fac'], .76, heat)), ramp.inputs['Fac'])
    marks = ramp.color_ramp.elements
    while len(marks) < len(stops):
        marks.new(.5)
    for mark, (at_, colour) in zip(marks, stops):
        mark.position, mark.color = at_, (*k.linear(colour), 1)
    link(ramp.outputs['Color'], shader.inputs['Base Color'])
    link(ramp.outputs['Color'], shader.inputs['Emission Color'])
    shader.inputs['Emission Strength'].default_value, shader.inputs['Roughness'].default_value = .5, .9
    shader.inputs['Specular IOR Level'].default_value = 0
    return mat


def war():
    """The mushroom cloud: a billowing head of fire that cools to smoke where it rolls under, a stem through a ring of vapour, dust below."""
    wall('#3c0a0c')
    halo(0, 5, 21, '#a8241a', 15.9, 1.)
    halo(0, -11, 22, '#ff9a30', 15.8, 1., .16)
    head = _fireball(-1.5, 13.5, (.10, '#33221f'), (.28, '#6e4236'), (.42, '#b23c12'), (.58, '#f07a16'), (.76, '#ffc23c'), (.93, '#fff3b4'))
    earth = _fireball(-15.5, -1, (.10, '#7c4a34'), (.40, '#b87450'), (.70, '#eeb684'), (.95, '#ffe6b8'))
    # the stem flares into the head and into the ground
    loft([(-14.5, 0, 2, 9.5, 5), (-12.4, 0, 2, 5.6, 4), (-9.6, 0, 2, 3.2, 2.6), (-5, 0, 2, 2.3, 2.0), (-1, 0, 2, 2.7, 2.4), (2.5, 0, 2, 6.0, 4)],
         earth, None, line=wide(.35))
    # one head: a flat dark belly, a rolled rim and a dome of many billows
    lumps = [ball((0, 2.4, 5.4), (11.0, 5.6, 4.6), head, line=0), ball((0, 2.4, 7.6), (9.4, 5.2, 5.2), head, line=0)]
    lumps += [ball((11.2*cos(a), 1.6-3.6*sin(a), 3.9-.5*sin(a)), (2.9, 2.6, 2.5), head, line=0) for a in (pi*i/8 for i in range(9))]
    for x, z, r in ((-9.6, 6.6, 2.9), (9.8, 6.4, 2.8), (-7.8, 9.0, 2.9), (7.6, 9.2, 3.0), (-4.6, 11.0, 3.1), (4.2, 11.2, 3.2), (-.2, 12.0, 3.1), (-6.0, 6.6, 3.0), (5.6, 6.8, 3.1),
                    (-2.2, 8.4, 3.2), (2.4, 8.0, 2.9), (-.2, 5.2, 2.8)):
        lumps.append(ball((x, -1.0-.14*(11-abs(x)), z), (r, r*.8, r*.92), head, line=0))
    fuse(lumps, .28, head, None, line=wide(.45), soften=2)
    # the ring of vapour, seen a little from above, and the dust along the ground
    cord([(6.6*cos(2*pi*i/36), 2+4.2*sin(2*pi*i/36), -4.2+1.3*sin(2*pi*i/36)) for i in range(36)], .72, ink('#f0c8a0', .9, glow=.35), closed=True, line=wide(.25))
    dust = [ball((x, -2, z), (w, 2.6, h), earth, line=0) for x, z, w, h in (
        (-14, -14.6, 4, 2.2), (-10, -14, 3.6, 2.9), (-6.2, -14.4, 3.2, 2.7), (-2.4, -15, 3.2, 2.2), (2, -15, 3.2, 2.2), (6, -14.2, 3.3, 2.9), (10.4, -14, 3.6, 3.0), (14.4, -14.6, 4, 2.2))]
    fuse(dust, .28, earth, None, line=wide(.35), soften=2)


def men(colour):
    """Three of them, standing in the light of their gang."""
    look(3)
    # At button size a hatband alone is barely a pixel. Carry the same
    # colour across the exposed backdrop as well as the hats and ties.
    wall(GANG[colour], glow=.22)
    halo(0, -8, 19, '#241c18', 15.9, .8)
    for x, y, z, s, coat, felt, turn, legs in ((-9.4, 4, 5.6, 2.35, '#7a5c40', '#5a4430', 24, '#5a4634'), (9.6, 4, 5.0, 2.35, '#8a8c90', '#55575c', -24, '#6a6c70'),
                                               (0, -3, 7.0, 2.7, '#b0742e', '#8c5a24', 0, '#4a3420')):
        root = person((x, y, z), s, coat, shirt='#fbf6ea', tie=GANG[colour], hat=(felt, GANG[colour]), turn=(4, 0, turn), lift=0)
        for side in (-1, 1):
            trouser(root, [(side*.8, 0, -5), (side*1.05, 0, -9.6)], legs, 1.1, .85)
            arm(root, [(side*2.35, 0, -2.5), (side*3.0, -.2, -4.2), (side*1.6, -1.6, -4.8)], coat, r=.75, tip=.6, fist=.5)


# --- graphs ----------------------------------------------------------------

def power():
    """One man's shadow over the whole city."""
    wall('#e09a5c', glow=.35)
    halo(0, 13, 24, '#f6cc94', 15.9, .8, .6)
    halo(0, -8, 22, '#b8604a', 15.8, .7, .6)
    dusk = '#4a4c44'
    person((0, 8, 7.4), 4.6, dusk, shirt=dusk, tie=dusk, hat=(dusk, '#3a3c36'), turn=(0, 0, 0), eyes=False, skin=dusk, line=.3)
    for x, w, h, tone in ((-13, 5, -2, '#6a3828'), (-8.4, 4, 1.4, '#5a2e22'), (-3.6, 4.4, -3.4, '#74402c'), (1.4, 4.6, -.6, '#5a2e22'), (6.4, 4.4, -2.8, '#6a3828'),
                          (11.6, 5, 1.0, '#74402c')):
        box(x-w/2, x+w/2, -30, h, 0, tone, 3, .2, .35)
        if x in (-8.4, 11.6):
            cord([(x, 1, h), (x, 1, h+4.4)], .45, ink(tone, .7), None, line=0)
        for z in range(-13, int(h)-1, 3):
            for dx in (-1.1, 1.1):
                box(x+dx-.45, x+dx+.45, z, z+1.3, -.4, '#f8d080', .3, 0, glow=.4)


def assets():
    wall('#5a3a1c')
    halo(0, 2, 20, '#f8d440', 15.9, 1.)
    gold = k.foil((.05, '#6a4210'), (.34, '#b87c24'), (.58, '#e8b03c'), (.84, '#fbe08c'), (.97, '#fffbe0'))
    for row, n in enumerate((4, 3, 2, 1)):
        for i in range(n):
            x, z = (i-(n-1)/2)*7.4, -13.4+row*4.7
            plate([(x-3.6, z), (x+3.6, z), (x+2.5, z+4.3), (x-2.5, z+4.3)], row*1.2-4, 6, gold, None, .4, line=wide(.5))
            plate([(x-1.7, z+1.2), (x+1.7, z+1.2), (x+1.3, z+3.1), (x-1.3, z+3.1)], row*1.2-4.4, .6, gold, None, .15, line=0)
    dollar((0, 8.6), 5.4, ink('#c8241a', .4, glow=.12), line=.6, y=-4, bar=ink('#f04432', .4, glow=.12))


def turf():
    streets(5.6, .8, .8, block='#c8b48e', road='#f4ead0')
    stroke([(-2.0, 13, 18), (1.4, 13, 8), (-1.8, 13, 0), (3.4, 13, -8), (1.6, 13, -18)], 2.0, '#5a94c8', soft=8, line=.3)
    w = .8*o.unit**.4
    for colour, path in (('#d8281a', ((-16, 6.4), (-4.8, 6.4), (-4.8, .8), (-10.4, .8), (-10.4, -4.8), (-16, -4.8))),
                         ('#2f62d0', ((16, 12), (6.4, 12), (6.4, 3.6), (12, 3.6), (12, -2), (16, -2))),
                         ('#22a83c', ((-16, -10.4), (-7.6, -10.4), (-7.6, -16))), ('#f0941c', ((6.4, -16), (6.4, -7.6), (16, -7.6)))):
        for i, ((x0, z0), (x1, z1)) in enumerate(zip(path, path[1:])):
            box(min(x0, x1)-w, max(x0, x1)+w, min(z0, z1)-w, max(z0, z1)+w, 10.4-.05*i, colour, 1, .2, .25, glow=.25)


def ranks():
    """Row upon row of men."""
    wall('#3a2418')
    n = 3
    for row, (z, y, s) in enumerate(((9.6, 8, 2.5), (2.6, 3, 2.75), (-5.0, -3, 3.0))):
        for i in range(n+row % 2):
            x = (i-(n-1+row % 2)/2)*9.4
            person((x, y, z), s, ('#7a5636', '#8a6440', '#96704a')[row], shirt='#fbf6ea', tie='#4a2c1a', hat=('#6a4a2c', '#2c1a10'), eyes=False, turn=(6, 0, 0), line=.4)


def loyalty():
    """The boss holds out his hand, and the ring is kissed."""
    wall('#8f8380')
    halo(-5, 9, 19, '#d9cdc2', 15.9, .95)
    halo(9, -13, 15, '#5c403c', 15.8, .8)
    # The man bends to it: brow, nose and lips against the light, eyes lowered.
    man = at(19.7, 2, -1.9, .335, (0, -20, 0))
    tab_profile.head(man, -1, '#dc9e74', '#2a1a14', build=1.0, beard=.45, nose=1.04, smile=-.4)
    # A big hand, palm down, seen from the side of the thumb. The fingers hang loose.
    skin = ink('#d29468', .5)
    tab_profile.grain(skin, .5, .03)
    clay = [cord(curve([(-19, -4, -8.6), (-13, -4.4, -6.6), (-8, -4.8, -5.2)], 8), lambda t: 3.3+.4*t, skin, line=0, n=24),
            ball((-6.6, -5, -5.8), (5.0, 3.6, 3.9), skin, line=0), ball((-3.0, -5, -5.2), (3.6, 3.7, 3.1), skin, line=0)]
    for i, (dx, dz, r) in enumerate(((0, 0, 1.95), (.7, .15, 1.95), (.5, -.25, 1.85), (-.6, -.9, 1.6))):
        y = -7.6+i*2.5
        clay.append(cord(curve([(-3.4+dx, y, -4.0+dz), (.8+dx, y-.2, -4.2+dz), (4.2+dx, y-.3, -6.4+dz), (4.0+dx, y-.2, -10.0+dz), (.4+dx, y, -11.6+dz)], 8), lambda t, r=r: r*(1.05-.26*t), skin,
                         line=0, n=20))
        clay.append(ball((-1.6+dx, y, -3.7+dz), (1.9, 1.5, 1.7), skin, line=0))
    clay.append(cord(curve([(-9.6, -8.0, -7.0), (-6.4, -9.4, -8.8), (-3.0, -10.4, -9.6), (.6, -10.6, -9.4)], 8), lambda t: 2.1-.6*t, skin, line=0, n=20))
    fuse(clay, .2, skin, None, line=wide(.45), soften=5)
    crease = ink('#8a4a34', .8)
    cord(curve([(-2.6, -9.7, -7.4), (.2, -9.9, -7.5), (2.4, -9.7, -8.2)], 6), .2*o.unit**.5, crease, None, line=0)
    # The ring stands on the first finger, its stone against his lips.
    gold = k.foil((.05, '#6a4210'), (.34, '#b87c24'), (.58, '#e8b03c'), (.84, '#fbe08c'), (.97, '#fffbe0'))
    ring = at(1.0, -7.8, -4.5, 1.4, (0, 14, 0))
    cord([(0, 1.6*cos(2*pi*i/32), 1.6*sin(2*pi*i/32)) for i in range(32)], .5, gold, ring, closed=True, line=wide(.3))
    loft([(1.3, 0, -.2, 1.5, 1.4), (2.1, 0, -.2, 1.95, 1.8), (2.5, 0, -.2, 1.75, 1.65)], gold, ring, line=wide(.35))
    ruby = ink('#e01a1c', .08, glow=.25)
    loft([(2.2, 0, -.2, 1.65, 1.55), (3.0, 0, -.2, 1.5, 1.4), (3.7, 0, -.2, .8, .75)], ruby, ring, line=wide(.3), n=8, smooth=False)
    ball((-.5, -1.1, 3.3), (.34, .2, .28), ink('#fff4ee', .3, glow=.8), ring, line=0)
    linen, wool = ink('#fbf6ea', .8, glow=.2), ink('#33333c', .85, glow=.05)
    loft([(-13.6, -4.4, -6.6, 4.0, 4.3), (-11.4, -4.5, -6.1, 4.0, 4.2)], linen, None, axis='x', line=wide(.4))
    loft([(-26, -4, -11.0, 5.4, 6.0), (-16, -4.3, -7.4, 5.0, 5.2), (-13.2, -4.4, -6.5, 4.8, 4.9)], wool, None, axis='x', line=wide(.5))


def _chart():
    wall('#c89a68')
    box(-13.6, 13.6, -13.6, 13.6, 4, '#8a5a34', 3, .8, .6)
    box(-11.4, 11.4, -11.4, 11.4, 3, '#fffaf0', 1, .2, .3, glow=.35)
    step = 4.4 if not o.small else 5.6
    for i in range(-2, 3):
        box(-11, 11, i*step-.12*o.unit, i*step+.12*o.unit, 2.6, '#d8d0bc', .3, 0)


def _plot(points, colour, y=0, r=.75, fill=None):
    if fill:
        shape([(points[0][0], -10.4), *points, (points[-1][0], -10.4)], 2, fill, .4, 0, glow=.25)
    stroke([(x, y, z) for x, z in points], r*o.unit**.5, colour, line=.2, glow=.2)


def line():
    _chart()
    _plot([(-10, -5), (-6.4, 6.4), (-3.0, 2.0), (.4, 7.6), (4.0, -1.6), (7.0, 3.4), (10, 2.4)], '#d8281a', fill='#e8d8b4')


def bars():
    _chart()
    for i, h in enumerate((4, 9.6, 14.6, 8.4, 17.4, 12.4)):
        x = -9.0+i*3.6
        box(x-1.4, x+1.4, -10.4, -10.4+h, 0, '#d8281a', 2, .3, .35, glow=.12)


def mine():
    _chart()
    _plot([(-10, -6), (-5.4, 7.4), (-1.6, .6), (2.4, 6.4), (6.0, -3.0), (10, 1.0)], '#d8281a', fill='#efe4c8')
    _plot([(-10, -8.4), (-4, -5.4), (3, -7.6), (10, -6.6)], '#cbb68c', 1)


def everyone():
    _chart()
    _plot([(-10, -4), (-5.4, 7.0), (-1.0, .4), (4.4, 6.4), (10, .6)], '#d8281a')
    _plot([(-10, 4.6), (-4.4, .8), (1.0, 4.4), (5.4, -1.0), (10, 7.4)], '#2f62d0', -.6)
    _plot([(-10, 8.4), (-3.4, 5.0), (3.0, 9.0), (10, 4.0)], '#2f9a3c', -1.2)
    _plot([(-10, -8.4), (-3.4, -4.4), (3.4, -8.0), (10, -5.6)], '#f0941c', -1.8)


# --- the Gangs page and the two rails --------------------------------------

def barman():
    """He hears everything, and writes it down."""
    look(5)
    wall('#8a4a28')
    for z in (4.4, 12.4):
        box(-30, 30, z-1.0, z, 9, '#5a2c16', 5, .2, .3)
    for i, (x, tone) in enumerate(((-13, '#3a6a4a'), (-10, '#8c2a1c'), (6.6, '#2f4a7a'), (9.6, '#c8a24c'), (12.8, '#3a6a4a'), (-7, '#c8a24c'))):
        loft([(4.4, x, 8, 1.2, 1.2), (8.0, x, 8, 1.2, 1.2), (9.4, x, 8, .5, .5), (11.0, x, 8, .5, .5)], ink(tone, .2, glow=.1), None, line=wide(.35))
    person((-1.4, 1, 6.6), 3.7, '#f3eee0', shirt='#f3eee0', tie='#f3eee0', locks='#1c1618', turn=(6, 0, 10), skin='#a86c44')
    plate([(-4.6, -.6), (2.0, -.6), (4.4, -12), (-7.0, -12)], -5.6, .8, ink('#fffaf0', .8, glow=.25), None, .3, line=wide(.45))
    box(-40, 40, -40, -10.4, -4, '#6a3418', 8, .5, .35)
    arm(None, [(-9.4, -2, -3.4), (-11.6, -6, -8.8), (-4.4, -9, -9.4)], '#f6f1e4', skin='#a86c44', r=2.3, tip=1.8, cuff=None, fist=1.8)
    arm(None, [(6.2, -2, -3.4), (9.0, -6, -8.8), (2.4, -9.4, -9.4)], '#f6f1e4', skin='#a86c44', r=2.3, tip=1.8, cuff=None, fist=1.8)
    pad = at(9.0, -9, -7.4, 1, (-16, 6, 0))
    box(-4.4, 4.4, -5, 5.6, 0, '#e8b84c', 1, .3, .5, pad)
    for z in (3.2, .6, -2.0):
        box(-3, 3, z-.5, z+.4, -.5, '#8a5c1c', .3, 0, 0, pad)


def spy():
    """Followed through a pair of field glasses."""
    wall('#2f6ac0')
    halo(3, 3, 14, '#7fb8f0', 15.9, .95)
    cast.light()
    look = Look(flesh='#dda37a', lid='#b97c5a', locks='#8a7a68', gaze=0., jaw=1.05, eyes=1.12)
    _, root, _, cloth = cast.figure((-1.0, 0, -5.9), 1.2, look, Dress('#4a4030', '#5c503c', silk='#5a2e1c', chalk=''), '#6e6a60', '#3e3a33', turn=30, face=46)
    cast.sides(cloth, root)
    r, d = 9.6, 6.6
    # everything outside the two round fields of view is black
    a0 = pi-Vector((-d, 0)).angle(Vector((1, 0)))+.82
    edge = [(d+r*cos(t), r*sin(t)) for t in (-pi+a0+(2*pi-2*a0)*i/40 for i in range(41))]
    edge += [(-d+r*cos(t), r*sin(t)) for t in (a0+(2*pi-2*a0)*i/40 for i in range(41))]
    n = len(edge)
    mask = mesh([(x, -20, z) for x, z in edge]+[(x*5, -20, z*5) for x, z in edge], [(i, (i+1) % n, (i+1) % n+n, i+n) for i in range(n)],
         ink('#0b0b0f', 1), None, line=0)
    mask.visible_shadow = mask.visible_diffuse = False


def planner():
    look(10)
    wall('#0e0c0e')
    halo(0, 6, 15, '#4a3828', 15.9, .9)
    coat = '#7a4024'
    root = person((0, 3, 7.4), 3.5, coat, shirt='#fbf6ea', tie='#fbf6ea', turn=(16, 0, 0), nod=(10, 0, 0))
    cap(root, '#3a2c22')
    box(-40, 40, -40, -8.4, -2, '#4a2a18', 20, .4, .3)
    map_ = at(0, -8, -8.0, 1, (-56, 0, 0))
    for s in (-1, 1):
        box(min(0, s*15), max(0, s*15), -5.4, 6.4, 0, '#fbf4e2', .5, .2, .4, at(0, 0, 0, 1, (0, 0, s*5), map_), glow=.3)
    for a, b in (((-12, -2), (-3, 3)), ((-3, 3), (4, -1)), ((4, -1), (12, 3))):
        stroke([(a[0], -1.2, a[1]), (b[0], -1.2, b[1])], .55*o.unit**.4, '#d8281a', map_, glow=.2)
    for s in (-1, 1):
        arm(None, [(s*7.4, 0, -.6), (s*11.4, -4, -3.4), (s*11.6, -9.4, -8.0)], '#8a4a2c', r=2.3, tip=1.7, fist=1.7)


def strapped():
    """Instruments laid out beside a strapped hand."""
    wall('#26262c')
    halo(-4, 8, 18, '#6a6c74', 15.9, .9)
    for i in range(-3, 4):
        stroke([(-30, 14.6, i*7-9), (30, 14.6, i*7+9)], .25, '#17171c')
    hand((1.6, 4, 6.6), 4.6, (0, 206, 0), curl=(.25, .3, .32, .4), thumb=(46, .3), skin='#8d8a88', cuff='#a8a8a8', sleeve='#4a4a50', reach=9, flip=-1)
    box(6.6, 9.4, -2, 14, -3, '#3a2a20', 1.6, .3, .45, at(0, 0, 0, 1, (0, 28, 0)))
    look(26)
    steel = k.foil(*STEEL)
    dish = at(-4.4, -8, -8.0, 1)
    loft([(-3, 0, 0, 5.4, 5.4), (0, 0, 0, 7.8, 7.8), (1.4, 0, 0, 8.4, 8.4), (1.4, 0, 0, 7.6, 7.6), (-1.6, 0, 0, 4.6, 4.6)], steel, dish, line=wide(.6))
    knife = at(2.8, -14, -1.4, 1, (0, -52, 0))
    cord([(0, 0, 0), (11.4, 0, 0)], 1.15, ink('#c8241a', .35), knife, line=wide(.5))
    shape([(-9.4, .2), (-4, 1.6), (.2, 1.2), (.2, -1.2), (-6, -1.4)], -.4, steel, .8, .2, .45, knife)


def beating():
    wall('#c81e14')
    halo(4, 6, 18, '#f04a30', 15.9, .9)
    brass = k.foil((.05, '#3a2010'), (.36, '#7a4c28'), (.62, '#b8824c'), (.86, '#ecc490'), (.97, '#fff4dc'))
    root = at(1.6, 2, 0, 1, (0, 24, 0))
    for i in range(4):
        z = 9.6-i*6.0
        cord([(-3.0+3.0*cos(2*pi*j/28), 0, z+3.0*sin(2*pi*j/28)) for j in range(28)], 1.15, brass, root, closed=True, line=wide(.5))
    plate([(.4, 12.4), (4.4, 10.4), (6.6, 4), (6.6, -4), (4.4, -12), (.4, -12.4), (2.6, -4), (2.6, 4)], -1.2, 2.6, brass, root, .7, line=wide(.6))
    knife = at(-.6, -6, .6, 1, (0, -44, 0))
    steel = k.foil(*STEEL)
    shape([(16.4, 0), (11, 2.1), (-3, 2.3), (-3, -1.7), (12, -1.7)], -1, steel, 1, .35, .6, knife)
    box(-4.4, -2.8, -4.4, 4.8, -1.6, '#1c1c22', 2.4, .4, .5, knife)
    cord([(-4.4, 0, .2), (-13.6, 0, .2)], 1.7, ink('#1c1c22', .35), knife, line=wide(.6))


def burial():
    look(12)
    wall('#8a5a34')
    for i, (x, z) in enumerate((x*2.6-16+(j % 2)*1.3, 15-j*2.5) for j in range(13) for x in range(13)):
        blob((x, 13.4, z), (1.5, .5, .9), ('#c8641c', '#8a4a1c', '#e0962c', '#6a3a1c', '#b87830')[(i*7+i//13) % 5], glow=.08)
    stone, pale = ink('#a4a6a8', .8), ink('#c4c4c2', .8)
    pts = [(-6.4, -12), (6.4, -12), (6.4, 6)]+[(6.4*cos(t), 6+6.4*sin(t)) for t in (pi*i/16 for i in range(1, 16))]+[(-6.4, 6)]
    plate([(x-1.0, z) for x, z in pts], 2, 3.6, stone, None, .6, line=wide(.6))
    plate([(x*.76-1.0, z*.80+.4) for x, z in pts], 1.4, 1, pale, None, .2, line=wide(.2))
    n = 32
    cord([(-1.0+4.4*cos(2*pi*i/n), -.6, 0+4.4*sin(2*pi*i/n)) for i in range(n)], 1.45, ink('#6a6a34', .9), closed=True, line=wide(.45))
    loft([(-14.6, -1, -4, 9.4, 5), (-11.6, -1, -4, 9.0, 4.6), (-10.4, -1, -4, 7.4, 3.6)], pale, None, line=wide(.5))
    for x, w in ((11.4, 1.1),):
        box(x-w, x+w, -11, 13.4, 5, stone, 2, .4, .5)
        box(x-4.0, x+4.0, 6.4, 8.8, 4.8, stone, 2.2, .4, .5)
    plate([(-15.4, -6), (-10.6, -6), (-10.6, 7), (-13, 9.4), (-15.4, 7)], 7, 2, stone, None, .4, line=wide(.45))


def release():
    look(8)
    wall('#0a0b0f')
    halo(0, 2, 17, '#5a7a94', 15.9, .8)
    shape([(-3.4, -10), (6.4, -10), (6.4, 12), (-3.4, 12)], 12, '#f6fbff', .5, 0, glow=1.)
    shape([(-3.4, -9.6), (6.4, -9.6), (12.6, -30), (-9.4, -30)], 11, '#a8c8dc', .3, 0, glow=.8)
    leaf = at(-3.8, 10, 0, 1, (0, 0, 40))
    box(-10.0, 0, -11.4, 12.4, 0, '#c4bcac', 1, .2, .55, leaf, glow=.12)
    for z0, z1 in ((1.6, 10.4), (-9.4, -.6)):
        box(-8.4, -1.6, z0, z1, -.5, '#a89e8c', .5, .2, .3, leaf)
    blob((-8.8, -1.4, .4), .85, '#e8b43c', leaf, .3)


def don(colour):
    """A rival boss, close enough to see his hatband."""
    wall('#e2d6c4', glow=.2)
    halo(-6, 8, 18, '#fbf4e6', 15.9, .9)
    cast.light()
    band = GANG[colour]
    look = Look(flesh='#e2a67c', lid='#bd8060', locks='#3a261a', jaw=1.12, frown=2.2, smile=-1.6, brow=2.7, gaze=.9)
    trunk, root, _, cloth = cast.figure((0, 0, -10.7), 1.75, look, Dress('#8c5a2a', '#a06a34', silk=band, chalk=''), '#6e4c26', band, turn=4, face=-13, tilt=(-4, 2, 0))
    cast.sides(cloth, root)
    # A fur collar turned up round the lapels.
    fur = ink('#4a3a22', .95)
    for s in (-1, 1):
        ruff = cord(curve([(s*1.6, 2.6, 3.0), (s*4.4, .4, 2.0), (s*4.9, -3.0, -.4), (s*3.6, -5.2, -4.4), (s*3.0, -5.4, -9)], 14), lambda t: 1.0+.7*sin(pi*min(1, .15+t)), fur,
                    trunk, line=0, n=40)
        cast.carve(ruff, lambda x, y, z: (.13*np.sin(9*x+7*z)+.1*np.sin(17*z-5*x), .12*np.sin(11*z+4*x), .13*np.sin(13*x-9*z)))
        k.outline(ruff, wide(.4))


def files():
    """A drawer full of case files."""
    look(26)
    wall('#6e1410', y=26)
    halo(-8, 8, 18, '#a82a20', 25.9, .8)
    case = at(1.6, 0, -4.4, .98, (0, 0, -34))
    face, steel, dark = ink('#c4c0ac', .5), ink('#9c988a', .5), ink('#3a382f', .7)
    box(-8.4, 8.4, -9.4, 3.4, -12, face, 1.4, .4, .55, case)
    box(-3.4, 3.4, -4.4, -2.2, -12.8, '#5d5b4f', 1, .3, .35, case)
    box(-8.4, 8.4, -9.4, 2.4, -10.6, dark, 20, .3, .4, case)
    for x in (-8.4, 7.4):
        box(x, x+1.0, -9.4, 3.4, -10.6, steel, 20, .2, .4, case)
    for i in range(5):
        fold = at(-1.0+i*.5, -7.4+i*3.6, 3.0, 1, (-8-i*3, -8+i*4, 0), case)
        shape([(-7.0, -2), (7.0, -2), (7.0, 7.4), (2.0, 7.4), (.8, 9.4), (-5.4, 9.4), (-7.0, 7.4)], 0, '#f2c42c' if i % 2 else '#e0a41c', .8, .2, .5, fold, glow=.12)


# --- the newspaper's seals: grey line engravings ---------------------------

def _seal():
    k.INK = '#1a1a1a'
    wall('#dcdad2', glow=.35)


GREY, PALE, DARK = '#a4a4a0', '#f0eee8', '#4a4a4a'


def deals():
    _seal()
    for x, w, h in ((-10.4, 4, -2), (-6.6, 4, 4), (-2.6, 4.4, 9.4), (2.4, 4.4, 12.4), (6.8, 4, 6), (10.4, 4, -1)):
        box(x-w/2, x+w/2, -8.4, h, 6, GREY if x < 0 else PALE, 3, .2, .7)
        for z in range(-6, int(h)-1, 3):
            box(x-w*.28, x+w*.28, z, z+1.3, 5.4, DARK, .4, 0)
    cord([(2.4, 7, 12.4), (2.4, 7, 15)], .4, ink(DARK), None, line=0)
    dollar((0, -3.8), 8.6, ink(PALE, .5, glow=.2), line=1.3, y=-6)


def arrests():
    _seal()
    steel = ink('#5c5c5c', .4)
    for s in (-1, 1):
        cord([(s*6.8+5.4*cos(2*pi*i/36), 0, -5.0+5.4*sin(2*pi*i/36)) for i in range(36)], .95, steel, closed=True, line=wide(.6))
        box(s*3.4-1.9, s*3.4+1.9, .4, 4.4, -1, steel, 2.4, .6, .6)
    for i in range(3):
        cord([((i-1)*2.1+1.3*cos(2*pi*j/16), 0, 5.0+.9*sin(2*pi*j/16)) for j in range(16)], .5, steel, closed=True, line=wide(.4))
    plate([(-3.6, 13.2), (0, 14.4), (3.6, 13.2), (3.2, 8.6), (0, 6.2), (-3.2, 8.6)], -2, 1.6, ink(DARK, .5), None, .4, line=wide(.6))
    spike(0, 10.6, 5, 2.3, 1.0, -2.6, PALE, pi/2)


def crimes():
    _seal()
    root = revolver((1.0, 0, 1.2), 1.72, (0, 0, 0), line=1.0)
    root.scale.x = -1.72
    grey = ink('#8c8c88', .45)
    for part in root.children_recursive:
        if part.type == 'MESH':
            part.data.materials[0] = grey


def charity():
    _seal()
    loft([(-10.4, 0, 0, 5, 4), (-8.8, 0, 0, 5, 4), (-7.6, 0, 0, 3.6, 3), (-3.4, 0, 0, 9.6, 8), (.4, 0, 0, 11.6, 9), (1.8, 0, 0, 12.2, 9.4)], ink('#7c7c78', .4), None,
         line=wide(1.0))
    box(-12.8, 12.8, .4, 2.2, -10, PALE, 1.2, .5, .7)
    for x in (-5.4, 0, 5.4):
        stroke([(x, 0, 4.4), (x-1.6, 0, 7.0), (x+1.4, 0, 9.6), (x-.4, 0, 13.0)], .95, DARK, soft=8)


def deaths():
    _seal()
    pts = [(-8, -9.4), (8, -9.4), (8, 7)]+[(8*cos(t), 7+6.4*sin(t)) for t in (pi*i/14 for i in range(1, 14))]+[(-8, 7)]
    plate(pts, 2, 3, ink(GREY, .8), None, .6, line=wide(1.0))
    plate([(x*.8, z*.86+.6) for x, z in pts], 1.4, 1, ink(PALE, .8, glow=.2), None, .2, line=wide(.3))
    for z, w in ((7.4, 3.0), (4.4, 4.4), (1.4, 3.6), (-1.6, 4.4), (-4.6, 3.0)):
        box(-w, w, z-.75, z+.75, .6, DARK, .5, .1)
    for i in range(12):
        x = -12.4+i*2.25
        shape([(x-1.1, -12), (x+1.1, -12), (x+(.9 if i % 2 else -.7), -7.4)], -2, '#6a6a66', .8, .1, .5)


def politics():
    _seal()
    grey = ink('#494943', .6)
    for s in (-1, 1):
        # Broad flight feathers with paper showing between their tips.
        for i in range(4):
            z = 6.8-i*3.3
            wing = [(s*3, z), (s*9, z+.4), (s*(12.7-i*.3), z+2.4-i*1.4),
                    (s*(11.5-i*.4), z-.4-i*1.4), (s*8, z-2), (s*3, z-2.4)]
            plate(wing, 1, 1, grey, None, .15, line=wide(.35))
    ball((0, 0, 10.4), (2.5, 2.3, 2.4), ink(PALE, .6, glow=.2), None, line=wide(.8))
    cord(curve([(-1.6, 0, 10.6), (-3.6, 0, 10.6), (-4.4, 0, 9.0)], 6), lambda t: 1.15-.85*t, ink(DARK), None, line=wide(.4))
    blob((-1.0, -2.2, 11.2), .5, '#1a1a1a')
    plate([(-6, 7), (6, 7), (6, -2), (3.6, -7.4), (0, -10.4), (-3.6, -7.4), (-6, -2)], -3, 2.4, ink(PALE, .7, glow=.2), None, .4, line=wide(1.0))
    box(-5.4, 5.4, 3.8, 6.4, -3.6, DARK, .6, .1)
    for x in (-3.6, 0, 3.6):
        plate([(x-.75, 3.4), (x+.75, 3.4), (x+.75, -3.4-(3.4 if x == 0 else 0)), (x-.75, -3.4-(3.4 if x == 0 else 0))], -3.5, .6, ink(DARK), None, 0, line=0)
    for s in (-1, 1):
        cord([(s*2.4, 0, -9), (s*5.4, 0, -12.4)], .9, grey, None, line=wide(.5))


def front():
    _seal()
    for j, dx in enumerate((3.0, 1.6, 0)):
        leaf = at(dx-1.0, 4-j*1.6, 0, 1, (0, -4+j*2, 0))
        box(-9.4, 9.4, -11.4, 10.4, 0, PALE if j == 2 else GREY, .8, .2, 1.0, leaf, glow=.2)
    box(-7.4, 7.4, 6.4, 9.0, -.6, DARK, .4, .1, 0, leaf)
    box(-7.4, .4, -2.4, 4.8, -.6, '#7c7c78', .4, .1, .5, leaf)
    for z in (4.0, 1.4, -1.2):
        box(2.2, 7.4, z-.8, z+.7, -.6, '#8c8c88', .4, 0, 0, leaf)
    for z in (-4.8, -7.4):
        for x0, x1 in ((-7.4, -.6), (1.2, 7.4)):
            box(x0, x1, z-.8, z+.7, -.6, '#8c8c88', .4, 0, 0, leaf)


BUILDERS = {
    **{f'caller_{c}': partial(caller, c) for c in GANG}, **{f'aside_{c}': partial(aside, c) for c in GANG}, **{f'snitch_{c}': partial(snitch, c) for c in list(GANG)[:4]}, 'underboss': underboss,
    **{fn.__name__: fn for fn in (handclasp, peace, truce, hostile, war)}, **{f'men_{c}': partial(men, c) for c in GANG},
    **{fn.__name__: fn for fn in (power, assets, turf, ranks, loyalty, line, bars, mine, everyone, barman, spy, planner, strapped, beating, burial, release)},
    **{f'don_{c}': partial(don, c) for c in list(GANG)[:4]}, 'files': files,
    **{fn.__name__: fn for fn in (deals, arrests, crimes, charity, deaths, politics, front)},
}
