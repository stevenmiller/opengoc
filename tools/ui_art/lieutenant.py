# SPDX-License-Identifier: GPL-3.0-or-later
"""Sculpted characters for the painted keys: the lieutenant on his tabs, and the parts the other faces share.

Blender 5.2, called by the scenes_*.py files. A figure is modelled in the units of its scene; a head
has its own (chin 0, crown 100, the face towards negative y), as in tab_profile.py, whose hat they wear.
`Look` casts a face and `Dress` a coat. The defaults are the lieutenant's.
"""
from dataclasses import dataclass
from math import cos, exp, pi, sin

import bmesh
import bpy
from mathutils import Vector
import numpy as np

import key_models as k
from key_models import ball, cord, curve, fuse, ink, loft, mesh
import order_models as o
from order_models import at, halo, wall, wide
import tab_profile


def tone(colour, factor):
    """The same paint, lighter or darker."""
    return '#'+''.join(f'{min(255, round(int(colour[i:i+2], 16)*factor)):02x}' for i in (1, 3, 5))


@dataclass(frozen=True)
class Look:
    flesh: str = '#e6ab80'
    lid: str = '#c1835f'
    hollow: str = '#8a4f38'     # inside the ear
    palm: str = '#cf9168'       # hands catch more light than a face under a hat
    locks: str = '#33221c'
    brows: str = ''             # the colour of the hair, unless given
    hair: str = 'cropped'       # for a hat; 'parted' is a full head and 'fringe' leaves the crown bald
    gaze: float = 1.7           # how far the irises turn towards the viewer
    brow: float = 2.3
    frown: float = 0.
    smile: float = 0.
    jaw: float = 1.             # width of the lower face
    eyes: float = 1.            # larger in a face that prints under ten pixels wide
    glow: float = 0.            # evens out the light on a small face
    shut: bool = False          # both lids down


@dataclass(frozen=True)
class Dress:
    wool: str = '#4b4441'
    facing: str = '#59514d'
    linen: str = '#fbf6ea'
    silk: str = '#a81812'
    chalk: str = '#9a908a'      # empty for a plain cloth
    cut: str = 'lapels'         # or a 'tunic' closed to the neck, or a 'shirt'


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


def wool(colour, mottle=.13, chalk=Dress.chalk):
    """A flat worsted with a chalk stripe wherever the mesh's `stripe` value passes a whole number."""
    cloth = ink(colour, .92)
    tab_profile.grain(cloth, .55, .05, mottle=mottle)
    if o.small or not chalk:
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
    blend.inputs[7].default_value = (*k.linear(chalk), 1)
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
    arm = cord(path, girth, material, root, line=0, n=n)
    stripe(arm, [6*(1-abs(2*i/n-1)) for _ in path for i in range(n)])
    bend = Vector(points[3])

    def folds(x, y, z):
        near = np.exp(-(((x-bend.x)/4.4)**2+((z-bend.z)/3.6)**2))
        wave = np.sin(1.9*(x*.75+z*1.0)+seed)*.17+np.sin(3.1*(x*.5-z)+seed*2)*.08
        lazy = np.sin(1.1*(x-z*.4)+seed*3)*.06
        return 0, -(wave*near+lazy), (wave*near+lazy)*.5
    carve(arm, folds)
    k.outline(arm, wide(line))


def coat(root, dress=Dress()):
    cloth, lapel = wool(dress.wool, chalk=dress.chalk), wool(dress.facing, .08, dress.chalk)
    linen, silk = ink(dress.linen, .8, glow=.12), ink(dress.silk, .42)
    body = loft([(z, 0, cy, rx, ry) for z, cy, rx, ry in TRUNK], cloth, root, square=SQUARE, n=72, line=wide(.45))
    stripe(body, [v.co.x/2.1+.5 for v in body.data.vertices])
    if dress.cut != 'lapels':
        band = lapel if dress.cut == 'tunic' else cloth
        loft([(.6, 0, 1.2, 3.1, 3.0), (2.2, 0, 1.2, 2.9, 2.85), (3.7, 0, 1.4, 2.6, 2.55)], band, root, n=48, line=wide(.3))
        cord([(x, float(chest(x, z))-.02, z) for x, z in ((.3, 1.0), (.4, -3), (.5, -8), (.4, -18))], .10, ink('#2a2322', .9), root, line=0)
        return cloth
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


def girth(t):
    """A sleeve from its rounded head to the cuff."""
    return (2.42-.18*sin(pi*min(1, t*2))-.72*max(0, t-.45)/.55)*min(1, .25+t/.10)**.5


def cuff(path, linen, root):
    a, b = Vector(path[-2]), Vector(path[-1])
    way = (b-a).normalized()
    cord([b-way*.2, b+way*.55], 1.36, linen, root, line=wide(.3), n=28)


def bent(shoulder, elbow, wrist, depth, size, taper, material, root, line=.7, tip=.85):
    """A thick sleeve in two straight lengths, turning at the elbow as round as the sleeve itself.

    `depth` lists how far forward the forearm lies from elbow to wrist; from in front it is a straight line.
    `tip` is how far the end rounds off, 0 for a flat cuff.
    """
    top, corner, end = (Vector(v) for v in (shoulder, elbow, wrist))
    down, over = (corner-top).normalized(), (end-corner).normalized()
    seam, point = (down+over).normalized(), (down-over).normalized()
    n, verts = 48, []

    def ring(p, way, r):
        side = way.cross(Vector((0, 1, 0))).normalized()
        up = side.cross(way)
        return [p+r*(cos(2*pi*i/n)*side+sin(2*pi*i/n)*up) for i in range(n)]

    def cut(points, way, sign):
        """Nothing inside the bend passes the seam, where the two lengths meet in a fold."""
        return [p-way*(max(0, sign*(p-corner).dot(seam))*sign/way.dot(seam)) for p in points]
    for i in range(1, 7):
        verts += ring(top+down*size*(1-cos(pi*i/12)), down, size*sin(pi*i/12))
    start = top+down*size
    for i in range(1, 11):
        verts += cut(ring(start.lerp(corner, i/10), down, size), down, 1)
    fold = verts[-n:]
    for i in range(1, 10):
        turned = ring(corner, down.lerp(over, i/10).normalized(), size)
        verts += [q if (q-corner).dot(point) > 0 else f for q, f in zip(turned, fold)]
    for i in range(25):
        s = i/24
        lie = float(np.interp(s, np.linspace(0, 1, len(depth)), depth))
        verts += cut(ring(corner.lerp(end, s)+Vector((0, lie-corner.y-(end.y-corner.y)*s, 0)), over, size*(1-taper*s)), over, -1)
    last = Vector((end.x, depth[-1], end.z))
    for i in range(1, 9):
        verts += ring(last+over*size*(1-taper)*tip*sin(pi*i/17)**.8, over, size*(1-taper)*cos(pi*i/17)**.75)
    rows = len(verts)//n
    faces = [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(rows-1) for i in range(n)]
    arm = mesh(verts, faces+[tuple(range(n)), tuple(range((rows-1)*n, rows*n))], material, root, smooth=True, line=0)
    stripe(arm, [7*(1-abs(2*i/n-1)) for _ in range(rows) for i in range(n)])
    skin_ = bmesh.new()
    skin_.from_mesh(arm.data)
    bmesh.ops.remove_doubles(skin_, verts=skin_.verts, dist=.004)
    crook = corner-point*size/down.dot(seam)
    soft = [v for v in skin_.verts if (v.co-crook).length < 1.5]
    for _ in range(12):
        bmesh.ops.smooth_vert(skin_, verts=soft, factor=.5, use_axis_x=True, use_axis_y=True, use_axis_z=True)
    skin_.to_mesh(arm.data)
    skin_.free()
    k.outline(arm, wide(line))
    # The dark line would cross itself in the fold, and at the shoulder the sleeve is part of the coat.
    group = arm.vertex_groups.new(name='line')
    for v in arm.data.vertices:
        group.add([v.index], min(1, max(0, (v.co-crook).length-1)/2.4, max(0, (v.co-top).dot(down)-size*.4)/2.6), 'REPLACE')
    arm.modifiers['Keyline'].vertex_group = group.name


def arms(cloth, root):
    """Arms folded level across the lower chest, set out in the plane of the picture.

    Both upper arms hang straight down. The left forearm lies on top and its cuff goes in behind the right
    upper arm. The right forearm runs underneath, and its fingers come up to rest on the left upper arm.
    """
    bent((-5.9, -2, -2.5), (-6.15, -11.2, -12.6), (4.6, -8.4, -12.0), (-11.2, -10.8, -9.4, -8.5, -8.4, -8.4, -8.4, -8.4, -8.4, -8.4), 2.1, .18, cloth, root, line=.6)
    bent((6.1, -4, -2.4), (6.4, -12.0, -10.9), (-3.75, -9.9, -10.4), (-12.0, -12.0, -11.8, -11.4, -10.7, -9.9), 2.2, .12, cloth, root, line=.6, tip=0)
    cord([(-3.2, -10.0, -10.4), (-4.0, -9.2, -10.35)], 1.6, ink(Dress.linen, .7, glow=.2), root, line=wide(.4), n=40)
    flesh = ink(Look.palm, .62, glow=.4)
    for x, z in ((4.2, -5.7), (4.9, -6.45), (5.0, -7.25), (4.7, -8.0)):
        y = -9.6-.55*(-5.7-z)
        cord(curve([(x-3.4, y+.4, z-1.9), (x-1.7, y-.3, z-.75), (x-.5, y, z-.1), (x, y+.3, z+.05)], 6), lambda t: .56-.08*t, flesh, root, line=wide(.4))


def sides(cloth, root, which=(-1, 1)):
    """Arms that hang out of the picture."""
    for s in which:
        sleeve([(s*5.0, 1.0, -3.2), (s*6.9, .9, -3.1), (s*8.1, .2, -5.4), (s*8.3, -.4, -9.5), (s*8.0, -1.4, -14), (s*7.4, -2.4, -19)], girth, cloth, root, s*1.3)


# --- the head --------------------------------------------------------------

def skin(flesh, glow=0.):
    material = ink(flesh, .5)
    shader = material.node_tree.nodes['Principled BSDF']
    if glow:
        shader.inputs['Emission Color'].default_value = (*k.linear(flesh), 1)
        shader.inputs['Emission Strength'].default_value = glow
    shader.inputs['Specular IOR Level'].default_value = .3
    shader.inputs['Subsurface Weight'].default_value = .06
    shader.inputs['Subsurface Radius'].default_value = (3, 1.2, .7)
    shader.inputs['Subsurface Scale'].default_value = 1
    spots = [((0, 8), (30, 15), (.62, .58, .60), .55), ((0, 38), (9, 9), (1.0, .72, .64), .5), ((0, 22), (12, 4), (.80, .52, .48), .5)]
    for s in (-1, 1):
        spots += [((s*24, 14), (15, 20), (.60, .56, .58), .6), ((s*22, 39), (12, 9), (1.0, .74, .66), .5),
                  ((s*15, 52), (10, 7), (.62, .44, .40), .6)]
    tab_profile.stain(material, flesh, spots, 1)
    tab_profile.grain(material, 1.6, .08)
    return material


_casts = {}


def cast_head(root, look, clay_):
    """The bare clay head. A second one of the same build is copied: a crowd need not be modelled man by man."""
    bare = look.hair != 'cropped'
    key = look.jaw, look.eyes, bare
    if key not in _casts:
        made = model_head(root, look, clay_, bare)
        data = made.data
        parts = {}
        for name, rows, field, kind, size in (('co', data.vertices, 'co', np.float32, 3), ('at', data.loops, 'vertex_index', np.int32, 1),
                                              ('first', data.polygons, 'loop_start', np.int32, 1), ('count', data.polygons, 'loop_total', np.int32, 1)):
            parts[name] = np.empty(len(rows)*size, kind)
            rows.foreach_get(field, parts[name])
        _casts[key] = parts
        return made
    parts = _casts[key]
    data = bpy.data.meshes.new('Head')
    data.vertices.add(len(parts['co'])//3)
    data.vertices.foreach_set('co', parts['co'])
    data.loops.add(len(parts['at']))
    data.loops.foreach_set('vertex_index', parts['at'])
    data.polygons.add(len(parts['first']))
    data.polygons.foreach_set('loop_start', parts['first'])
    data.polygons.foreach_set('use_smooth', [True]*len(parts['first']))
    data.update(calc_edges=True)
    data.materials.append(clay_)
    made = bpy.data.objects.new('Head', data)
    k.coll.objects.link(made)
    made.parent = root
    return made


def model_head(root, look, clay_, bare):
    skull = [ball((0, 5, 62), (36, 43, 37), clay_, line=0),
             loft([(1, 0, -27, 8, 7), (3.5, 0, -25, 14.5, 13), (9, 0, -20, 20.5, 19.5), (17, 0, -15, 25.5, 25), (27, 0, -10, 29, 30), (39, 0, -6, 32, 34),
                   (50, 0, -3, 33.5, 37), (62, 0, 0, 34.5, 39), (74, 0, 2, 34, 39)], clay_, square=.86, n=64, line=0)]
    # Chin, muzzle and nose. The bridge starts in the brow and widens into the bulb.
    skull += [ball((0, -33, 8), (12.5, 8, 8), clay_, line=0), ball((0, -34, 24), (15, 9, 11), clay_, line=0),
              loft([(33.6, 0, -44, 5, 6), (35.4, 0, -47, 6.4, 8.6), (38.5, 0, -48.6, 6.6, 9.2), (43, 0, -45.6, 5.0, 8.4), (49, 0, -42, 4.2, 6.8),
                    (56, 0, -38.4, 4.4, 5.6), (61, 0, -36, 6, 5)], clay_, line=0)]
    for s in (-1, 1):
        skull += [ball((s*13.5, -34, 61), (14, 7.5, 4.8), clay_, line=0),           # brow
                  ball((s*20, -23, 41), (11, 8.5, 9.5), clay_, line=0),            # cheekbone
                  ball((s*22, -5, 21), (6.6, 15, 15), clay_, line=0),              # angle of the jaw
                  ball((s*6.6, -44.6, 37), (3.7, 5, 3.8), clay_, line=0)]          # wing of the nose
        for lip in (((0, -43.6, 26.2), (s*6, -42, 26.4), (s*11.5, -37, 24.6)), ((0, -42.6, 20.4), (s*6, -41, 20.6), (s*11, -37, 22.6))):
            skull.append(cord(curve(lip, 6), lambda t: 2.5-1.5*t, clay_, line=0))
        skull.append(ball((s*35.5, 4, 47), (3.4, 8, 11), clay_, line=0))
    skull.append(loft([(-32, 0, 14, 25, 23), (-16, 0, 10, 23, 21.5), (2, 0, 4, 22.5, 21), (24, 0, 4, 23, 24)], clay_, line=0))
    if bare:                    # no hat to hide the forehead
        skull.append(ball((0, -17, 74), (27, 23.5, 21), clay_, line=0))
    clay = fuse(skull, .8, clay_, root, line=0, soften=10 if bare else 5)

    def features(x, y, z):
        front = np.clip((-y-8)/14, 0, 1)
        u = np.abs(x)
        back = 6.4/look.eyes*bump(u, z, 14, 52.4, 7.6, 5.4)+2.4*bump(u, z, 24, 27, 7, 9, .3)     # orbit, hollow cheek
        back += 1.7*bump(u, z, 14.5, 29, 1.9, 7.5, -.45)+1.6*bump(u, z, 0, 14.2, 9, 2.0)   # fold by the mouth, under the lip
        back += 2.2*bump(u, z, 11, 23.6, 2.2, 2)+1.5*bump(u, z, 0, 65, 2.2, 5)
        back -= 1.6*bump(u, z, 14, 45.4, 7, 1.6)
        low = np.clip((40-z)/22, 0, 1)*np.clip((z+4)/8, 0, 1)
        return x*(look.jaw-1)*low, back*front, 0
    return carve(clay, features)


def head(root, look=Look()):
    clay_ = skin(look.flesh, look.glow)
    clay = cast_head(root, look, clay_)
    k.outline(clay, wide(.34))
    dark, lash = ink(look.brows or look.locks, .7), ink('#24140f', .8)
    for s in (-1, 1):
        eye = Vector((s*14.4, -29.6, 52))
        big = look.eyes
        ball(eye, (7.2*big, 6.7*big, 6.5*big), ink('#dccfbc', .3), root, line=0)
        if not look.shut:
            ball(eye+Vector((look.gaze, -4.9*big, -.2)), (4.3*big, 2.4*big, 4.3*big), ink('#1a0e0a', .2), root, line=0)
        lid = ink(look.lid, .55)
        for lo, hi, size in ((-.50 if look.shut else .36*big, .98, 1.14), (-.98, -.56, 1.10)):
            rows, cols, points = 10, 32, []
            for j in range(rows):
                up = lo+(hi-lo)*j/(rows-1)
                r = (1-up*up)**.5*size
                points += [eye+Vector((6.6*big*r*cos(t), 6.4*big*r*sin(t), 6.2*big*size*up)) for t in (2*pi*i/cols for i in range(cols))]
            mesh(points, [(j*cols+i, j*cols+(i+1) % cols, (j+1)*cols+(i+1) % cols, (j+1)*cols+i) for j in range(rows-1) for i in range(cols)],
                 lid, root, smooth=True, line=0)
        cord([eye+Vector((7.3*big*cos(t), -7.1*big*sin(t), (-3.4*sin(t) if look.shut else 1.9)*big)) for t in (pi*i/16 for i in range(1, 16))], .95*big, lash, root, line=0)
        cord(curve([(s*5.0, -42.6, 58.4-look.frown), (s*10, -41.8, 60.6-look.frown*.4), (s*17, -38.8, 62.2), (s*25, -30.5, 59.6)], 8),
             lambda t: look.brow*(1-.5*t), dark, root, line=0)
        ball((s*5.0, -48.4, 33.8), (2.1, 2.2, 1.1), ink('#3a1812', .9), root, line=0)
        if look.hair == 'cropped':        # in front of the ear, then round to the nape
            loft([(38, s*31.6, 0, 2, 3), (44, s*33.6, .6, 2.4, 4.6), (56, s*34.2, 1, 2.8, 6.4), (72, s*34.4, 4, 3.4, 15)], dark, root, line=0)
        ear(root, s, clay_, look.hollow)
    if look.hair == 'cropped':
        loft([(26, 0, 22, 19, 15), (34, 0, 22, 27, 21), (48, 0, 16, 33.5, 30), (72, 0, 8, 36.6, 41)], dark, root, line=0)
    else:
        mop(root, look)
    # A set mouth: the seam turns down at the corners.
    cord(curve([(-12.4, -36.6, 21.6+look.smile), (-7, -42.6, 23.4), (0, -44.8, 23.3), (7, -42.6, 23.5), (12.4, -36.6, 22.2+look.smile)], 8),
         lambda t: .6+.95*sin(pi*t), ink('#4a1c16', .9), root, line=0)


def ear(root, s, tone, hollow):
    rim = [(s*34.6, -4, 55), (s*37.8, -2, 60), (s*39.6, 4, 60.5), (s*40, 9, 55), (s*38.8, 8, 47), (s*36.6, 3, 40), (s*34.8, -1, 38)]
    fuse([cord(curve(rim, 8), 1.7, tone, line=0), ball((s*35.6, 3, 49), (2.6, 7, 10.5), tone, line=0), ball((s*35.4, 0, 40), (2.4, 3.4, 3.6), tone, line=0)],
         .5, tone, root, line=wide(.2), soften=3)
    ball((s*38, 1.6, 50), (1.3, 3.2, 5.6), ink(hollow, .9), root, line=0)


def mop(root, look):
    """Hair without a hat: combed over from a side part, or only round the back of a bald head."""
    hair = ink(look.locks, .5)
    tab_profile.grain(hair, 2.2, .5, (1, 1, .25), .22)
    full = look.hair == 'parted'
    turn = (0, 30, 50, 62, 74, 86, 106, 116, 132, 180)          # degrees round from the nose
    edge = (85, 83, 77, 64, 47, 50, 57, 48, 36, 29)
    rows, cols = 26, 120
    span = np.linspace(-180, 180, cols, endpoint=False) if full else np.linspace(66, 294, cols)
    away = np.abs((span+180) % 360-180)
    low = np.arcsin(np.clip((np.interp(away, turn, edge)-62)/40.5, -.95, .95))
    high = np.full(cols, pi/2) if full else np.arcsin(np.clip((np.interp(away, (66, 90, 180), (66, 76, 88))-62)/40.5, -.95, .95))
    points = []
    for j in range(rows):
        t = j/(rows-1)
        rise = low+(high-low)*t
        # Comb channels; the lips of the hair roll in to the scalp.
        a = np.radians(span)
        comb = .55*np.cos(13*a+5*rise)+.3*np.cos(29*a+9*rise)
        lift = (.8+comb)*min(1, t*6)*(1 if full else min(1, (1-t)*6))-(1.6 if t == 0 or not full and t == 1 else 0)
        if full:
            sweep = np.exp(-((a+.15)/.75)**2)*np.exp(-((rise-.95)/.45)**2)
            part = np.exp(-((a-.62)/.05)**2)*np.exp(-((rise-.9)/.5)**2)
            lift = lift+4.2*sweep-2.6*part
        points += list(zip((38.4+lift)*np.cos(rise)*np.sin(a), 5-(45.6+lift)*np.cos(rise)*np.cos(a), 62+(39.4+lift)*np.sin(rise)))
    wrap = cols if full else cols-1
    mesh(points, [(j*cols+i, j*cols+(i+1) % cols, (j+1)*cols+(i+1) % cols, (j+1)*cols+i) for j in range(rows-1) for i in range(wrap)],
         hair, root, smooth=True, line=wide(.24))


def hat(root, felt=FELT, band=BAND):
    seat_ = at(0, 2, -8, .95, (0, 0, -90), root)
    seat_.scale.z = 1.18
    tab_profile.felt(seat_, 1, felt, band, False)
    for part in seat_.children:
        k.outline(part, wide(.26))


def light():
    """Lower the key a little, so that it reaches the eyes below a brim."""
    k.scene.world.node_tree.nodes['Background'].inputs['Strength'].default_value *= 1.15
    suns = [lamp for lamp in k.coll.objects if lamp.type == 'LIGHT']
    suns[0].rotation_euler = Vector((-.85, -1.1, .62)).to_track_quat('Z', 'Y').to_euler()


def figure(where, size, look=Look(), dress=Dress(), felt=None, band=BAND, turn=7, face=-21, nod=3, tilt=(-3, 3, 0), skull=1., sunk=0.):
    """Coat, head and hat. Returns the trunk, a seat for the arms, the head and the cloth.

    `where` is the pit of the neck. At size 1 the head is about eleven units high.
    """
    x, y, z = where
    trunk = at(x, y, z-1.4*size, size, (0, 0, turn))
    cloth = coat(trunk, dress)
    top = at(x-.2*size, y-.5*size, z+(1.5-sunk)*size, .106*size*skull, (nod, 0, face))
    head(top, look)
    if felt:
        hat(at(0, 0, 0, 1, tilt, top), felt, band)
    return trunk, at(x, y, z, size, (0, 0, turn)), top, cloth


def underboss():
    """Arms folded level, hat low, the body a little turned and the face to us."""
    wall('#b4b6bc', glow=.15)
    halo(-6, 9, 12, '#eeece8', 15.9, .8)
    light()
    dress = Dress(wool='#4d4a3e', facing='#5a5648', chalk='#8f8a78')
    # The small book's window is wider for its height, and he fills it.
    where, size = ((-2.6, 0, 3.2), 1.) if o.small else ((-1.35, 0, 3.1), .95)
    *_, cloth = figure(where, size, dress=dress, felt=FELT, turn=-24, face=-16, skull=.87, sunk=.9)
    arms(cloth, at(*where, size))
