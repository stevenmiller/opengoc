# SPDX-License-Identifier: GPL-3.0-or-later
"""The man in the cell: a striped suit cut in cloth, on the card portraits' own sculpted head.

Metres, feet at the origin, facing -y. The stripes are woven in: they follow the length of each
piece (the UV map's v, in metres), so they bend with the folds, sleeves and trouser legs.
"""
from math import cos, pi, sin, tau
from pathlib import Path
import sys

import bpy
from mathutils import Vector, noise

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from portraits import bust, cast
from portraits import render as studio

HEAD = .0050        # metres to one unit of the portrait sculpt
CHIN = 1.545
LOOK = cast.Look((), 'c99b79', ('buzz dark',), ('fierce',), ('frown',), '1d1410', iris='blue', temple=15.8, cheek=16.6,
                 jaw=14.6, corner=.88, chin=23, point=6, ridge=2.3, bone=2.1, hollow=1.1, nose=1.12, drop=.5, age=.6, shadow=.5)


def rgb(colour):
    return (*((i/255)**2.2 for i in bytes.fromhex(colour)), 1)


def plain(colour, rough=.8, metal=0):
    mat = bpy.data.materials.new(colour)
    mat.use_nodes = True
    shader = mat.node_tree.nodes['Principled BSDF']
    shader.inputs['Base Color'].default_value = rgb(colour)
    shader.inputs['Roughness'].default_value, shader.inputs['Metallic'].default_value = rough, metal
    return mat


def cloth(light, dark=None, band=.047, rough=.92, worn=.75):
    """Coarse cotton, unevenly washed. With a second colour it is striped across its length."""
    mat = plain(light, rough)
    tree = mat.node_tree
    new, link = tree.nodes.new, tree.links.new
    shader = tree.nodes['Principled BSDF']
    uv = new('ShaderNodeTexCoord').outputs['UV']
    colour = new('ShaderNodeRGB').outputs[0]
    colour.default_value = rgb(light)
    if dark:
        split = new('ShaderNodeSeparateXYZ')
        link(uv, split.inputs[0])
        turn = new('ShaderNodeMath')
        turn.operation, turn.inputs[1].default_value = 'PINGPONG', band
        link(split.outputs['Y'], turn.inputs[0])
        # Yarn does not change colour on a knife edge.
        soft = new('ShaderNodeMapRange')
        soft.inputs['From Min'].default_value, soft.inputs['From Max'].default_value = band*.47, band*.53
        link(turn.outputs[0], soft.inputs['Value'])
        mix = new('ShaderNodeMix')
        mix.data_type = 'RGBA'
        mix.inputs[6].default_value, mix.inputs[7].default_value = rgb(light), rgb(dark)
        link(soft.outputs[0], mix.inputs[0])
        colour = mix.outputs[2]
    wash = new('ShaderNodeTexNoise')
    wash.inputs['Scale'].default_value, wash.inputs['Detail'].default_value = 9, 7
    stretch = new('ShaderNodeMapping')
    stretch.inputs['Scale'].default_value = (2.4, .8, 1)
    link(uv, stretch.inputs[0])
    link(stretch.outputs[0], wash.inputs['Vector'])
    fade = new('ShaderNodeMapRange')
    fade.inputs['From Min'].default_value, fade.inputs['From Max'].default_value = .3, .62
    fade.inputs['To Min'].default_value = worn
    link(wash.outputs['Fac'], fade.inputs['Value'])
    tint = new('ShaderNodeMix')
    tint.data_type, tint.blend_type = 'RGBA', 'MULTIPLY'
    tint.inputs[0].default_value = 1
    link(colour, tint.inputs[6])
    link(fade.outputs[0], tint.inputs[7])
    link(tint.outputs[2], shader.inputs['Base Color'])
    weave = new('ShaderNodeTexNoise')
    weave.inputs['Scale'].default_value = 260
    link(uv, weave.inputs['Vector'])
    bump = new('ShaderNodeBump')
    bump.inputs['Strength'].default_value, bump.inputs['Distance'].default_value = .35, .002
    link(weave.outputs['Fac'], bump.inputs['Height'])
    link(bump.outputs['Normal'], shader.inputs['Normal'])
    return mat


def sheet(rows, mat, closed=False, start=0):
    """One smooth piece of cloth through rows of points. Its UV map measures it in metres."""
    width = len(rows[0])
    verts = [tuple(p) for row in rows for p in row]
    across, along = [0], [start]
    middle = rows[len(rows)//2]
    for i in range(width):
        across.append(across[-1] + (Vector(middle[(i+1) % width]) - Vector(middle[i])).length)
    for a, b in zip(rows, rows[1:]):
        steps = sorted((Vector(q)-Vector(p)).length for p, q in zip(a, b))
        along.append(along[-1] + steps[len(steps)//2])
    faces, places = [], []
    for j in range(len(rows)-1):
        for i in range(width if closed else width-1):
            k = (i+1) % width
            faces.append((width*j+i, width*j+k, width*(j+1)+k, width*(j+1)+i))
            places += [(across[i], along[j]), (across[i+1], along[j]), (across[i+1], along[j+1]), (across[i], along[j+1])]
    mesh = bpy.data.meshes.new('Cloth')
    mesh.from_pydata(verts, [], faces)
    mesh.materials.append(mat)
    layer = mesh.uv_layers.new(name='Cut')
    for loop, place in zip(layer.data, places):
        loop.uv = place
    mesh.polygons.foreach_set('use_smooth', [True]*len(faces))
    ob = bpy.data.objects.new('Cloth', mesh)
    bpy.context.collection.objects.link(ob)
    return ob


def curve(points, n):
    """A soft line through points of any size, n steps to a span."""
    out = []
    for i in range(len(points)-1):
        p, q, r, s = (points[min(len(points)-1, max(0, i+k))] for k in (-1, 0, 1, 2))
        for k in range(n):
            t = k/n
            out.append(tuple(.5*(2*b + (c-a)*t + (2*a-5*b+4*c-d)*t*t + (3*b-a-3*c+d)*t**3) for a, b, c, d in zip(p, q, r, s)))
    return out + [tuple(points[-1])]


def fold(*at):
    return noise.noise(Vector(at))


def limb(stations, mat, crumple=.006, bunch=(), n=72, start=0, crease=0, steps=14):
    """A sleeve or a trouser leg. Stations are (x, y, z, half-width, half-depth); bunch lists where cloth piles up."""
    line = curve(stations, steps)
    rows = []
    for j, (x, y, z, w, d) in enumerate(line):
        a, b = line[max(0, j-1)], line[min(len(line)-1, j+1)]
        run = (Vector(b[:3])-Vector(a[:3])).normalized()
        side = run.cross(Vector((0, 1, 0))).normalized()
        back = side.cross(run)
        heap = sum(h*max(0, 1-abs(z-at)/reach) for at, reach, h in bunch)
        row = []
        for i in range(n):
            t = tau*i/n
            r = 1 + (crumple*fold(3*cos(t)+x*20, 3*sin(t), 9*z) + .6*crumple*fold(7*cos(t), 7*sin(t)+x*9, 3*z))/w
            r += heap*sin(75*z + 1.7*sin(t+x*30) + 2*fold(cos(t), sin(t), 5*z))/w
            r += crease*max(0, cos(4*(t-pi)))**6*(abs(t-pi) < .4)/w
            row.append(Vector((x, y, z)) + side*w*r*sin(t) + back*d*r*cos(t))
        rows.append(row)
    return sheet(rows, mat, True, start)


def blouse(mat):
    """The jacket, open at the throat and buttoned to the hem. The left front laps over the right."""
    shape = curve([(.728, .262, .158), (.80, .258, .156), (.95, .250, .150), (1.10, .250, .152), (1.25, .256, .158), (1.36, .252, .152),
                   (1.42, .236, .138), (1.458, .205, .118), (1.485, .160, .100), (1.508, .110, .085), (1.522, .078, .074)], 12)
    rows = []
    for z, w, d in shape:
        throat = max(0, (z-1.385)/.137)*.068
        split = max(0, (.775-z)/.047)*.020
        first, last = (throat + split - .004)/w, (throat + split - (.018 if z < 1.385 else 0))/w
        row = []
        for i in range(181):
            t = first + (tau-first-last)*i/180
            s, c = sin(t), cos(t)
            u, v = abs(s)**.86*(1 if s > 0 else -1), abs(c)**.86*(1 if c > 0 else -1)
            hang = min(1, max(0, (1.45-z)/.12))
            r = hang*(.010*fold(5*u, 5*v+3, 2.2*z) + .007*fold(11*u+9, 11*v, 3.1*z))
            # Pulls from the arm-pit towards the buttons, and the flare of the hem.
            r += .006*hang*max(0, 1-abs(z-1.22)/.2)*sin(40*z + 26*abs(u))*abs(u)
            r += .010*max(0, (.86-z)/.13)*sin(7*t)
            lap = -.006 if i > 172 else 0
            row.append((u*(w+r), -v*(d+r) + lap, z + .006*max(0, (.8-z)/.07)*sin(5*t)))
        rows.append(row)
    return sheet(rows, mat)


def hand(side, at):
    """Hanging loosely: the thumb to the front, the fingers half closed."""
    m = studio.Model()
    skin = LOOK.skin
    m.loft(skin, [(0, .021, .025, 0), (-.03, .021, .031, 0), (-.06, .020, .040, 0), (-.088, .018, .043, 0), (-.103, .013, .038, 0), (-.108, .002, .01, 0)])
    for k, (y, length) in enumerate(((-.031, .072), (-.011, .082), (.010, .077), (.030, .062))):
        bend = .010 + .006*k
        m.cord(skin, [(-.002, y, -.088), (0, 1.05*y, -.10-length*.35), (-bend, 1.08*y, -.10-length*.72), (-2.4*bend, 1.05*y, -.10-length)],
               [.0095, .0092, .0084, .0062])
    m.cord(skin, [(0, -.020, -.028), (-.006, -.044, -.058), (-.010, -.053, -.085), (-.012, -.052, -.108)], [.012, .0125, .0098, .0066])
    ob = m.place(0)
    ob.location = at
    ob.scale.x = side
    ob.rotation_euler = (.05, side*-.12, side*-.85)
    return ob


def shoe(x, turn):
    leather = plain('15131a', .28)
    rows = []
    for y, w, h, low in curve([(.088, .004, .03, .03), (.08, .026, .07, .012), (.045, .035, .095, .008), (-.01, .037, .098, .008), (-.06, .040, .074, .008),
                               (-.11, .046, .055, .008), (-.16, .043, .046, .009), (-.19, .028, .038, .012), (-.202, .003, .024, .02)], 8):
        rows.append([(w*cos(t), y, low + (h-low)*max(0, sin(t))**.8) for t in (pi*k/24 for k in range(25))])
    upper = sheet(rows, leather)
    sole = sheet([[(1.05*r[0][0] + (0 if r[0][0] > .01 else .004), 1.015*r[0][1], z), (-1.05*r[0][0], 1.015*r[0][1], z)] for r in rows for z in (.012,)], plain('1a1512', .7))
    parts = [upper, sole]
    for k in range(4):
        y = -.050 - .015*k
        h = .080 - .0062*k
        m = studio.Model()
        m.cord('201c1d', [(-.018, y, h-.004), (0, y-.003, h+.003), (.018, y, h-.004)], .0023)
        parts.append(m.place(0))
    for ob in parts:
        ob.location, ob.rotation_euler.z = (x, -.03, 0), turn


def face():
    """The portrait head: fierce brows, clean-shaven, with the stub of a cigar."""
    m = studio.Model()
    front = bust.head(m, LOOK, False)
    bust.eyes(m, LOOK, 'fierce narrow', False, front)
    bust.mouth(m, LOOK, 'frown', False, front)
    bust.hairdo(m, LOOK, 'buzz dark', False, front)
    leaf, ash = '3f2414', '8c8680'
    x, y, z = front(3.6, 32.6)
    way = Vector((.62, -.62, .42))
    m.cord(leaf, [Vector((x, y+.8, z)) + way*k for k in (0, 1, 7, 13)], [1.0, 1.25, 1.35, 1.25])
    m.cord(ash, [Vector((x, y+.8, z)) + way*k for k in (13, 14.4, 14.6)], [1.2, 1.0, .1])
    ob = m.place(0)
    for mat in ob.data.materials:      # the cell is far darker than the photographer's studio
        mat.node_tree.nodes['Principled BSDF'].inputs['Emission Strength'].default_value = 0
    ob.scale = (HEAD,)*3
    ob.location = (0, .004, CHIN - LOOK.chin*HEAD)
    return ob


def cap(mat):
    """A round cap in the same cloth, pulled down to the brows."""
    base = CHIN - LOOK.chin*HEAD
    rows = []
    for z, w, d in curve([(59.4, 16.9, 18.7), (60.2, 17.6, 19.4), (64, 17.8, 19.5), (69, 17.4, 19), (73.2, 15.4, 16.8), (75.8, 10.6, 11.6), (76.6, .3, .3)], 8):
        rows.append([(HEAD*w*sin(t), HEAD*(2.2-d*cos(t)), base + HEAD*(z + .5*cos(t) + .35*fold(3*sin(t), 3*cos(t), z/6))) for t in (tau*i/90 for i in range(90))])
    return sheet(rows, mat, True, .050)


def touch(ob, x, z):
    """The front of a piece at (x, z)."""
    bpy.context.view_layer.update()
    hit, at, *_ = ob.ray_cast(Vector((x, -1, z)), Vector((0, 1, 0)))
    if not hit:
        raise ValueError(f'no cloth at {x}, {z}')
    return at.y - .001


def stand():
    stripes = cloth('b9b7b0', '6d6a62')
    twill = cloth('aaa695', '605d52')
    black = cloth('0d0d10')
    face()
    cap(stripes)
    limb([(0, .012, 1.30, .17, .10), (0, .012, 1.40, .14, .105), (0, .010, 1.47, .082, .082), (0, .008, 1.505, .066, .070), (0, .004, 1.548, .064, .068), (0, .004, 1.556, .055, .06)],
         black, .002)
    coat = blouse(stripes)
    for z in (1.33, 1.235, 1.135, 1.03, .925, .83):
        m = studio.Model()
        m.bead('9a9384', 0, 0, 0, .0085, .0022, .0085)
        for x in (-.003, .003):
            m.bead('2c2823', x, -.002, 0, .0014, .0008, .0014)
        ob = m.place(0)
        ob.location = (-.020, touch(coat, -.020, z), z)
    for s in (-1, 1):
        limb([(s*.170, .012, 1.440, .020, .04), (s*.205, .012, 1.415, .056, .066), (s*.243, .012, 1.34, .066, .074), (s*.285, .012, 1.22, .063, .070), (s*.325, .004, 1.08, .060, .066),
              (s*.358, -.012, .97, .062, .066), (s*.383, -.026, .886, .062, .066)],
             stripes, .009, [(1.12, .12, .005), (1.36, .08, .003)], start=.012)
        limb([(s*.374, -.022, .92, .046, .050), (s*.388, -.030, .872, .044, .047), (s*.389, -.030, .868, .030, .032)], black, .003)
        hand(s, (s*.392, -.032, .885))
        limb([(s*.085, .012, .90, .118, .125), (s*.108, .010, .74, .112, .118), (s*.128, .004, .58, .106, .110), (s*.146, 0, .42, .103, .106), (s*.163, .006, .25, .104, .108),
              (s*.176, .010, .15, .104, .110), (s*.182, .008, .078, .105, .112)],
             twill, .008, [(.15, .08, .005), (.46, .10, .0025), (.70, .08, .003)], start=.02, crease=.010)
        shoe(s*.186, s*.30)
