# SPDX-License-Identifier: GPL-3.0-or-later
"""The lieutenant on the tabs down the edge of his page: arms folded, hat low, half turned from the light.

Blender 5.2, called by scenes_rivals.py. The figure is modelled in the units of its scene; the head
has its own (chin 0, crown 100, the face towards negative y), as in tab_profile.py, whose hat he wears.
"""
from math import cos, exp, pi, sin

import bpy
from mathutils import Vector
import numpy as np

import key_models as k
from key_models import ball, cord, curve, fuse, ink, loft, mesh
import order_models as o
from order_models import at, halo, wall, wide
import tab_profile

FLESH, SHADE, LOCKS = '#e6ab80', '#8a4f38', '#33221c'
PALM = '#cf9168'
WOOL, FACING, LINEN, SILK = '#4b4441', '#59514d', '#fbf6ea', '#a81812'
CHALK = '#9a908a'
FELT, BAND = '#4c4643', '#a81a12'


# --- cloth and clay --------------------------------------------------------

def carve(obj, move):
    """Bake a lump of clay and push its skin about: move(x, y, z) returns the three offsets."""
    baked = bpy.data.meshes.new_from_object(obj.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    obj.modifiers.clear()
    obj.data = baked
    at_ = np.empty(len(baked.vertices)*3, np.float32)
    baked.vertices.foreach_get('co', at_)
    at_ = at_.reshape(-1, 3)
    at_ += np.stack(np.broadcast_arrays(*move(*at_.T)), 1)
    baked.vertices.foreach_set('co', at_.ravel())
    baked.polygons.foreach_set('use_smooth', [True]*len(baked.polygons))
    baked.update()
    return obj


def wool(colour, mottle=.13):
    """A flat worsted with a chalk stripe wherever the mesh's `stripe` value passes a whole number."""
    cloth = ink(colour, .92)
    tab_profile.grain(cloth, .55, .05, mottle=mottle)
    if o.small:
        return cloth
    tree, add, link, shader = tab_profile.nodes(cloth)
    base = shader.inputs['Base Color'].links[0].from_socket
    value, near, ramp, blend = add('ShaderNodeAttribute'), add('ShaderNodeMath'), add('ShaderNodeMapRange'), add('ShaderNodeMix')
    value.attribute_name = 'stripe'
    near.operation, near.inputs[1].default_value = 'PINGPONG', .5
    ramp.interpolation_type = 'SMOOTHSTEP'
    ramp.inputs['From Min'].default_value, ramp.inputs['From Max'].default_value, ramp.inputs['To Min'].default_value = .16, .05, 0
    ramp.inputs['To Max'].default_value = .38
    blend.data_type = 'RGBA'
    blend.inputs[7].default_value = (*k.linear(CHALK), 1)
    link(value.outputs['Fac'], near.inputs[0])
    link(near.outputs[0], ramp.inputs['Value'])
    link(ramp.outputs[0], blend.inputs[0])
    link(base, blend.inputs[6])
    link(blend.outputs[2], shader.inputs['Base Color'])
    return cloth


def stripe(obj, values):
    layer = obj.data.attributes.new('stripe', 'FLOAT', 'POINT')
    layer.data.foreach_set('value', np.asarray(values, np.float32))
    return obj


def bump(u, v, cu, cv, w, h, lean=0.):
    u, v = u-cu, v-cv
    u, v = u*cos(lean)+v*sin(lean), -u*sin(lean)+v*cos(lean)
    return np.exp(-(u/w)**2-(v/h)**2)


# --- the coat --------------------------------------------------------------

# Height, centre in depth, half-width and half-depth. Padded shoulders over a deep chest.
TRUNK = ((-20, 1.2, 9.0, 4.6), (-12, 1.0, 8.6, 4.6), (-7, .8, 8.4, 4.8), (-3.4, .8, 8.5, 4.8), (-1.8, .9, 8.6, 4.4),
         (-.6, 1.1, 8.0, 3.9), (.4, 1.2, 6.7, 3.5), (1.4, 1.3, 5.0, 3.1), (2.1, 1.4, 3.6, 2.8), (2.4, 1.4, 3.0, 2.5))
SQUARE = .80


def chest(x, z):
    """Depth of the coat front at a place in the picture."""
    zs = [row[0] for row in TRUNK]
    cy, rx, ry = (np.interp(z, zs, [row[i] for row in TRUNK]) for i in (1, 2, 3))
    s = np.minimum(1, np.abs(x)/rx)**(1/SQUARE)
    return cy-ry*np.sqrt(np.maximum(0, 1-s*s))**SQUARE


def facing(left, right, lift, material, root, depth=.12, line=.3, rows=26, cols=12):
    """A piece of cloth lying on the chest, between two outlines from top to bottom."""
    a, b = (curve(edge, 8) for edge in (left, right))
    points = []
    for j in range(rows):
        t = j/(rows-1)
        p, q = (Vector([np.interp(t*(len(edge)-1), range(len(edge)), [v[i] for v in edge]) for i in (0, 1)]) for edge in (a, b))
        for i in range(cols):
            u = i/(cols-1)
            x, z = p.x+(q.x-p.x)*u, p.y+(q.y-p.y)*u
            points.append((x, float(chest(x, z))-(lift(u, t) if callable(lift) else lift), z))
    obj = mesh(points, [(j*cols+i, j*cols+i+1, (j+1)*cols+i+1, (j+1)*cols+i) for j in range(rows-1) for i in range(cols-1)],
               material, root, smooth=True, line=0)
    stripe(obj, [i/(cols-1)*2+.5 for j in range(rows) for i in range(cols)])
    thick = obj.modifiers.new('Cloth', 'SOLIDIFY')
    thick.thickness, thick.offset = depth, 0
    if line:
        k.outline(obj, wide(line))
    return obj


def sleeve(points, girth, material, root, seed, line=.45):
    """Shoulder to wrist in one skin, pulled into folds at the crook of the elbow."""
    path, n = curve(points, 14), 48
    arm = cord(path, girth, material, None, line=0, n=n)
    stripe(arm, [6*(1-abs(2*i/n-1)) for _ in path for i in range(n)])
    bend = Vector(points[3])

    def folds(x, y, z):
        near = np.exp(-(((x-bend.x)/4.4)**2+((z-bend.z)/3.6)**2))
        wave = np.sin(1.9*(x*.75+z*1.0)+seed)*.17+np.sin(3.1*(x*.5-z)+seed*2)*.08
        lazy = np.sin(1.1*(x-z*.4)+seed*3)*.06
        return 0, -(wave*near+lazy), (wave*near+lazy)*.5
    carve(arm, folds)
    k.outline(arm, wide(line))


def coat(root):
    cloth, lapel = wool(WOOL), wool(FACING, .08)
    linen, silk = ink(LINEN, .8, glow=.12), ink(SILK, .42)
    body = loft([(z, 0, cy, rx, ry) for z, cy, rx, ry in TRUNK], cloth, root, square=SQUARE, n=72, line=wide(.45))
    stripe(body, [v.co.x/2.1+.5 for v in body.data.vertices])
    # A stiff collar band, the closed front edge of the coat and its button.
    loft([(.6, 0, 1.2, 3.0, 2.9), (2.2, 0, 1.2, 2.75, 2.7), (3.5, 0, 1.4, 2.5, 2.45)], linen, root, n=48, line=wide(.2))
    cord([(x, float(chest(x, z))-.02, z) for x, z in ((.7, -7), (.9, -10), (1.0, -13), (.4, -18))], .10, ink('#2a2322', .9), root, line=0)
    ball((.1, float(chest(0, -10.9))-.1, -10.9), (.42, .2, .42), ink('#1d1817', .3), root, line=0)
    # Shirt front, then the tie over it with its knot and a dimple below.
    facing([(-1.5, 2.3), (-1.9, -1), (-.9, -8)], [(1.5, 2.3), (1.9, -1), (.9, -8)], .10, linen, root, line=0)
    facing([(-.42, .9), (-.62, -1), (-.92, -4), (-.9, -8)], [(.42, .9), (.62, -1), (.92, -4), (.9, -8)],
           lambda u, t: .34+.22*sin(pi*u)-.16*exp(-((u-.5)/.16)**2-(t/.25)**2), silk, root, line=.25)
    ball((0, float(chest(0, 1.2))-.42, 1.15), (.62, .42, .60), silk, root, line=wide(.25))
    for s in (-1, 1):
        # Collar points, the lapel folded back along its roll line, and the coat collar above the notch.
        facing([(s*.25, 2.0), (s*.6, 1.1), (s*1.35, .1)], [(s*2.0, 2.3), (s*2.0, 1.4), (s*1.5, .05)], lambda u, t: .42+.55*max(0, 1-t*1.6), linen, root, line=.22)
        facing([(s*1.75, 1.7), (s*1.75, -1.2), (s*.95, -5), (s*.5, -8)],
               [(s*3.9, .55), (s*4.75, -1.3), (s*3.2, -4.6), (s*.9, -8)],
               lambda u, t: .22+.42*sin(pi*min(1, u*1.1))*(1-.4*t), lapel, root)
        facing([(s*2.7, 2.35), (s*2.2, 1.9), (s*1.75, 1.3)], [(s*3.3, 2.1), (s*3.9, 1.45), (s*4.2, .7)],
               lambda u, t: .34+.30*sin(pi*u), lapel, root)
    return cloth


def arms(cloth, root):
    """His right forearm lies over the left. Each hand holds the other sleeve."""
    linen = ink(LINEN, .8, glow=.15)
    girth = lambda t: (2.42-.18*sin(pi*min(1, t*2))-.72*max(0, t-.45)/.55)*min(1, .25+t/.10)**.5
    under = [(5.0, 1.0, -3.2), (6.9, .9, -3.1), (8.1, .2, -5.4), (7.9, -2.4, -8.7), (2.6, -4.6, -8.8), (-3.2, -4.8, -6.4)]
    over = [(-5.0, 1.0, -3.2), (-6.9, .9, -3.1), (-8.1, .2, -5.4), (-7.8, -2.6, -9.2), (-2.0, -7.0, -8.7), (4.0, -7.4, -6.7)]
    sleeve(under, girth, cloth, root, 1.7)
    sleeve(over, girth, cloth, root, .4)
    for path, shift in ((over, 1), (under, -1)):
        a, b = Vector(path[-2]), Vector(path[-1])
        way = (b-a).normalized()
        cord([b-way*.2, b+way*.55], 1.36, linen, root, line=wide(.3), n=28)
    o.hand((5.9, -7.6, -5.8), 1.36, (180, -24, 0), skin=PALM, curl=(.20, .24, .28, .34), thumb=(40, .3), spread=6, cuff=None, flip=-1, line=.55, parent=root)
    o.hand((-5.2, -5.4, -5.4), 1.34, (180, 204, 0), skin=PALM, curl=(.22, .26, .30, .34), thumb=(40, .3), spread=6, cuff=None, flip=1, line=.55, parent=root)


# --- the head --------------------------------------------------------------

def skin():
    material = ink(FLESH, .5)
    shader = material.node_tree.nodes['Principled BSDF']
    shader.inputs['Specular IOR Level'].default_value = .3
    shader.inputs['Subsurface Weight'].default_value = .06
    shader.inputs['Subsurface Radius'].default_value = (3, 1.2, .7)
    shader.inputs['Subsurface Scale'].default_value = 1
    spots = [((0, 8), (30, 15), (.62, .58, .60), .55), ((0, 38), (9, 9), (1.0, .72, .64), .5), ((0, 22), (12, 4), (.80, .52, .48), .5)]
    for s in (-1, 1):
        spots += [((s*24, 14), (15, 20), (.60, .56, .58), .6), ((s*22, 39), (12, 9), (1.0, .74, .66), .5),
                  ((s*15, 52), (10, 7), (.62, .44, .40), .6)]
    tab_profile.stain(material, FLESH, spots, 1)
    tab_profile.grain(material, 1.6, .08)
    return material


def head(root):
    tone = skin()
    skull = [ball((0, 5, 62), (36, 43, 37), tone, line=0),
             loft([(1, 0, -27, 8, 7), (3.5, 0, -25, 14.5, 13), (9, 0, -20, 20.5, 19.5), (17, 0, -15, 25.5, 25), (27, 0, -10, 29, 30), (39, 0, -6, 32, 34),
                   (50, 0, -3, 33.5, 37), (62, 0, 0, 34.5, 39), (74, 0, 2, 34, 39)], tone, square=.86, n=64, line=0)]
    # Chin, muzzle and nose. The bridge starts in the brow and widens into the bulb.
    skull += [ball((0, -33, 8), (12.5, 8, 8), tone, line=0), ball((0, -34, 24), (15, 9, 11), tone, line=0),
              loft([(33.6, 0, -44, 5, 6), (35.4, 0, -47, 6.4, 8.6), (38.5, 0, -48.6, 6.6, 9.2), (43, 0, -45.6, 5.0, 8.4), (49, 0, -42, 4.2, 6.8),
                    (56, 0, -38.4, 4.4, 5.6), (61, 0, -36, 6, 5)], tone, line=0)]
    for s in (-1, 1):
        skull += [ball((s*13.5, -34, 61), (14, 7.5, 4.8), tone, line=0),           # brow
                  ball((s*20, -23, 41), (11, 8.5, 9.5), tone, line=0),            # cheekbone
                  ball((s*22, -5, 21), (6.6, 15, 15), tone, line=0),              # angle of the jaw
                  ball((s*6.6, -44.6, 37), (3.7, 5, 3.8), tone, line=0)]          # wing of the nose
        for lip in (((0, -43.6, 26.2), (s*6, -42, 26.4), (s*11.5, -37, 24.6)), ((0, -42.6, 20.4), (s*6, -41, 20.6), (s*11, -37, 22.6))):
            skull.append(cord(curve(lip, 6), lambda t: 2.5-1.5*t, tone, line=0))
        skull.append(ball((s*35.5, 4, 47), (3.4, 8, 11), tone, line=0))
    skull.append(loft([(-32, 0, 14, 25, 23), (-16, 0, 10, 23, 21.5), (2, 0, 4, 22.5, 21), (24, 0, 4, 23, 24)], tone, line=0))
    clay = fuse(skull, .8, tone, root, line=0, soften=5)

    def features(x, y, z):
        front = np.clip((-y-8)/14, 0, 1)
        u = np.abs(x)
        back = 6.4*bump(u, z, 14, 52.4, 7.6, 5.4)+2.4*bump(u, z, 24, 27, 7, 9, .3)     # orbit, hollow cheek
        back += 1.7*bump(u, z, 14.5, 29, 1.9, 7.5, -.45)+1.6*bump(u, z, 0, 14.2, 9, 2.0)   # fold by the mouth, under the lip
        back += 2.2*bump(u, z, 11, 23.6, 2.2, 2)+1.5*bump(u, z, 0, 65, 2.2, 5)
        back -= 1.6*bump(u, z, 14, 45.4, 7, 1.6)
        return 0, back*front, 0
    carve(clay, features)
    k.outline(clay, wide(.34))
    dark, lash = ink(LOCKS, .7), ink('#24140f', .8)
    for s in (-1, 1):
        eye = Vector((s*14.4, -29.6, 52))
        ball(eye, (7.2, 6.7, 6.5), ink('#dccfbc', .3), root, line=0)
        ball(eye+Vector((1.7, -4.9, -.2)), (4.3, 2.4, 4.3), ink('#1a0e0a', .2), root, line=0)
        lid = ink('#c1835f', .55)
        for lo, hi, size in ((.36, .98, 1.14), (-.98, -.56, 1.10)):
            rows, cols, points = 10, 32, []
            for j in range(rows):
                up = lo+(hi-lo)*j/(rows-1)
                r = (1-up*up)**.5*size
                points += [eye+Vector((6.6*r*cos(t), 6.4*r*sin(t), 6.2*size*up)) for t in (2*pi*i/cols for i in range(cols))]
            mesh(points, [(j*cols+i, j*cols+(i+1) % cols, (j+1)*cols+(i+1) % cols, (j+1)*cols+i) for j in range(rows-1) for i in range(cols)],
                 lid, root, smooth=True, line=0)
        cord([eye+Vector((7.3*cos(t), -7.1*sin(t), 1.9)) for t in (pi*i/16 for i in range(1, 16))], .95, lash, root, line=0)
        cord(curve([(s*5.0, -42.6, 58.4), (s*10, -41.8, 60.6), (s*17, -38.8, 62.2), (s*25, -30.5, 59.6)], 8),
             lambda t: 2.3*(1-.5*t), dark, root, line=0)
        ball((s*5.0, -48.4, 33.8), (2.1, 2.2, 1.1), ink('#3a1812', .9), root, line=0)
        # Cropped hair in front of the ear and round to the nape.
        loft([(38, s*31.6, 0, 2, 3), (44, s*33.6, .6, 2.4, 4.6), (56, s*34.2, 1, 2.8, 6.4), (72, s*34.4, 4, 3.4, 15)], dark, root, line=0)
        ear(root, s, tone)
    loft([(26, 0, 22, 19, 15), (34, 0, 22, 27, 21), (48, 0, 16, 33.5, 30), (72, 0, 8, 36.6, 41)], dark, root, line=0)
    # A set mouth: the seam turns down at the corners.
    cord(curve([(-12.4, -36.6, 21.6), (-7, -42.6, 23.4), (0, -44.8, 23.3), (7, -42.6, 23.5), (12.4, -36.6, 22.2)], 8),
         lambda t: .6+.95*sin(pi*t), ink('#4a1c16', .9), root, line=0)


def ear(root, s, tone):
    rim = [(s*34.6, -4, 55), (s*37.8, -2, 60), (s*39.6, 4, 60.5), (s*40, 9, 55), (s*38.8, 8, 47), (s*36.6, 3, 40), (s*34.8, -1, 38)]
    fuse([cord(curve(rim, 8), 1.7, tone, line=0), ball((s*35.6, 3, 49), (2.6, 7, 10.5), tone, line=0), ball((s*35.4, 0, 40), (2.4, 3.4, 3.6), tone, line=0)],
         .5, tone, root, line=wide(.2), soften=3)
    ball((s*38, 1.6, 50), (1.3, 3.2, 5.6), ink(SHADE, .9), root, line=0)


def hat(root):
    seat_ = at(0, 2, -8, .95, (0, 0, -90), root)
    seat_.scale.z = 1.18
    tab_profile.felt(seat_, 1, FELT, BAND, False)
    for part in seat_.children:
        k.outline(part, wide(.26))


def underboss():
    wall('#d4d4d0', glow=.2)
    halo(-4, 8, 16, '#f6f4ee', 15.9, .9)
    k.scene.world.node_tree.nodes['Background'].inputs['Strength'].default_value *= 1.15
    suns = [lamp for lamp in k.coll.objects if lamp.type == 'LIGHT']
    suns[0].rotation_euler = Vector((-.85, -1.1, .62)).to_track_quat('Z', 'Y').to_euler()
    trunk = at(0, 0, -1.4, 1, (0, 0, 7))
    arms(coat(trunk), at(0, 0, -1.0))
    top = at(-.2, -.5, 1.5, .106, (3, 0, -21))
    head(top)
    hat(at(0, 0, 0, 1, (-3, 3, 0), top))
