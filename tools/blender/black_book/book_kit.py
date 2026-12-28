# SPDX-License-Identifier: GPL-3.0-or-later
"""Materials, small parts and the camera for the Little Black Book's still lifes (Blender 5.2). See scenes.py."""
from math import cos, pi, radians, sin, tau
import random

import bmesh
import bpy
from mathutils import Vector


def start(size=1184):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine = 'CYCLES'
    s.cycles.samples, s.cycles.use_denoising = 96, True
    s.cycles.seed = 5
    try:
        prefs = bpy.context.preferences.addons['cycles'].preferences
        prefs.compute_device_type = 'OPTIX'
        prefs.get_devices()
        for d in prefs.devices:
            d.use = d.type == 'OPTIX'
        s.cycles.device = 'GPU'
    except (KeyError, TypeError):
        s.cycles.device = 'CPU'
    s.render.film_transparent = True
    s.render.resolution_x = s.render.resolution_y = size
    s.world = bpy.data.worlds.new('Room')
    s.world.use_nodes = True
    s.world.node_tree.nodes['Background'].inputs[0].default_value = (1, 1, 1, 1)
    s.world.node_tree.nodes['Background'].inputs[1].default_value = .12
    layer = s.view_layers[0]
    layer.use_pass_normal = layer.use_pass_z = layer.use_pass_object_index = True
    return s


def paint(name, grey, rough=.6, metal=0., bump=0., scale=30.):
    """A grey: the pencil knows no colour."""
    m = bpy.data.materials.get(name)
    if m:
        return m
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    t = m.node_tree
    b = t.nodes['Principled BSDF']
    b.inputs['Base Color'].default_value = (grey, grey, grey, 1)
    b.inputs['Roughness'].default_value, b.inputs['Metallic'].default_value = rough, metal
    if bump:
        n, h = t.nodes.new('ShaderNodeTexNoise'), t.nodes.new('ShaderNodeBump')
        n.inputs['Scale'].default_value, n.inputs['Detail'].default_value = scale, 6
        h.inputs['Strength'].default_value = bump
        t.links.new(n.outputs['Fac'], h.inputs['Height'])
        t.links.new(h.outputs['Normal'], b.inputs['Normal'])
    return m


def clear(name, bend):
    m = paint(name, .95, .0)
    b = m.node_tree.nodes['Principled BSDF']
    b.inputs['Transmission Weight'].default_value, b.inputs['IOR'].default_value = 1, bend
    return m


COUNT = [0]


def add(mesh, mat, at=(0, 0, 0), turn=(0, 0, 0), parent=None, bevel=0., smooth=False, seg=2, own=True):
    o = bpy.data.objects.new(mesh.name, mesh)
    bpy.context.scene.collection.objects.link(o)
    o.location, o.rotation_euler, o.parent = at, turn, parent
    if own:
        COUNT[0] += 1
    o.pass_index = COUNT[0]
    if mat:
        mesh.materials.append(mat)
    if bevel:
        m = o.modifiers.new('Bevel', 'BEVEL')
        m.width, m.segments, m.limit_method = bevel, seg, 'ANGLE'
    if smooth:
        mesh.polygons.foreach_set('use_smooth', [True]*len(mesh.polygons))
    return o


def group(at=(0, 0, 0), turn=(0, 0, 0), parent=None):
    o = bpy.data.objects.new('Group', None)
    bpy.context.scene.collection.objects.link(o)
    o.location, o.rotation_euler, o.parent = at, turn, parent
    return o


def box(size, mat, at=(0, 0, 0), turn=(0, 0, 0), parent=None, bevel=.01, own=True, seg=2):
    """A box about its middle."""
    b = bmesh.new()
    bmesh.ops.create_cube(b, size=1)
    bmesh.ops.scale(b, vec=size, verts=b.verts)
    mesh = bpy.data.meshes.new('Box')
    b.to_mesh(mesh)
    return add(mesh, mat, at, turn, parent, bevel, own=own, seg=seg)


def lathe(profile, mat, at=(0, 0, 0), turn=(0, 0, 0), parent=None, n=64, own=True, bevel=0.):
    """(radius, height) pairs turned about z."""
    v, f = [], []
    for r, z in profile:
        v += [(r*cos(tau*i/n), r*sin(tau*i/n), z) for i in range(n)]
    for j in range(len(profile)-1):
        f += [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for i in range(n)]
    mesh = bpy.data.meshes.new('Turned')
    mesh.from_pydata(v, [], f)
    o = add(mesh, mat, at, turn, parent, bevel, own=own)
    mesh.polygons.foreach_set('use_smooth', [True]*len(mesh.polygons))
    m = o.modifiers.new('Edges', 'EDGE_SPLIT')
    m.split_angle = radians(35)
    return o


def tube(points, r, mat, at=(0, 0, 0), turn=(0, 0, 0), parent=None, own=True):
    c = bpy.data.curves.new('Tube', 'CURVE')
    c.dimensions, c.bevel_depth, c.bevel_resolution, c.use_fill_caps = '3D', r, 6, True
    s = c.splines.new('NURBS')
    s.points.add(len(points)-1)
    for p, q in zip(s.points, points):
        p.co = (*q, 1)
    s.use_endpoint_u, s.order_u = True, min(4, len(points))
    c.materials.append(mat)
    o = bpy.data.objects.new('Tube', c)
    bpy.context.scene.collection.objects.link(o)
    o.location, o.rotation_euler, o.parent = at, turn, parent
    if own:
        COUNT[0] += 1
    o.pass_index = COUNT[0]
    return o


def lamp(at, to, power, size, spot=None):
    kind = 'SPOT' if spot else 'AREA'
    d = bpy.data.lights.new('Lamp', kind)
    d.energy = power
    if spot:
        d.spot_size, d.spot_blend, d.shadow_soft_size = radians(spot), .5, size
    else:
        d.size = size
    o = bpy.data.objects.new('Lamp', d)
    bpy.context.scene.collection.objects.link(o)
    o.location = at
    o.rotation_euler = (Vector(to)-Vector(at)).to_track_quat('-Z', 'Y').to_euler()
    return o


def camera(at, to, lens=60, shift=(0, 0)):
    c = bpy.data.cameras.new('Eye')
    c.lens, c.shift_x, c.shift_y = lens, *shift
    c.clip_end = 1000
    o = bpy.data.objects.new('Eye', c)
    bpy.context.scene.collection.objects.link(o)
    o.location = at
    o.rotation_euler = (Vector(to)-Vector(at)).to_track_quat('-Z', 'Y').to_euler()
    bpy.context.scene.camera = o


# ---- money

def note_face():
    """Engraving on a banknote, near enough for a pencil: a border, a portrait's oval and lines of small print."""
    m = bpy.data.materials.get('Banknote')
    if m:
        return m
    size = (256, 112)
    img = bpy.data.images.new('Banknote', *size)
    px = []
    rnd = random.Random(3)
    for y in range(size[1]):
        for x in range(size[0]):
            edge = min(x, y, size[0]-1-x, size[1]-1-y)
            oval = ((x-128)/27)**2+((y-56)/38)**2
            g = .80
            if edge < 5:
                g = .84
            elif edge < 15:
                g = .34+.14*((x+y) % 6 < 3)
            elif oval < 1:
                head = ((x-128)/11)**2+((y-64)/15)**2 < 1 or (y < 48 and ((x-128)/22)**2+((y-24)/22)**2 < 1)
                g = .33 if head else .62
            elif oval < 1.25:
                g = .3
            elif 28 < x < 78 and 34 < y < 80 or 178 < x < 228 and 34 < y < 80:
                g = .5 if (x*7+y*3) % 11 < 5 else .7
            elif y in range(22, 30) or y in range(84, 92):
                g = .5 if rnd.random() < .6 else .75
            px += [g, g, g, 1]
    img.pixels = px
    m = bpy.data.materials.new('Banknote')
    m.use_nodes = True
    t = m.node_tree
    tex = t.nodes.new('ShaderNodeTexImage')
    tex.image = img
    t.links.new(tex.outputs[0], t.nodes['Principled BSDF'].inputs['Base Color'])
    t.nodes['Principled BSDF'].inputs['Roughness'].default_value = .8
    return m


W, D = 1.56, .66         # a note, in decimetres


def bundle(at, turn=0., thick=.13, parent=None, seed=1, tilt=(0, 0), band=True):
    """A banded wad: loose leaves a little out of line, a printed face and a paper strap."""
    rnd = random.Random(seed)
    g = group(at, (tilt[0], tilt[1], turn), parent)
    pale, line = paint('Leaves', .74, .85), paint('Leaves in shade', .46, .9)
    COUNT[0] += 1
    n = max(4, round(thick/.016))
    for i in range(n):
        off = (rnd.gauss(0, .007), rnd.gauss(0, .006))
        box((W, D, thick/n*.96), pale if i % 2 else line, (off[0], off[1], thick*(i+.5)/n), (0, 0, rnd.gauss(0, .006)), g, 0, own=False)
    mesh = bpy.data.meshes.new('Face')
    mesh.from_pydata([(-W/2, -D/2, 0), (W/2, -D/2, 0), (W/2, D/2, 0), (-W/2, D/2, 0)], [], [(0, 1, 2, 3)])
    uv = mesh.uv_layers.new()
    for loop, co in zip(uv.data, ((0, 0), (1, 0), (1, 1), (0, 1))):
        loop.uv = co
    add(mesh, note_face(), (0, 0, thick+.003), parent=g, own=False)
    if band:
        COUNT[0] += 1
        box((.34, D+.022, thick+.02), paint('Strap', .88, .7), (0, 0, thick/2), parent=g, bevel=.004, own=False)
    return g
