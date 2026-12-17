# SPDX-License-Identifier: GPL-3.0-or-later
"""Original motor vehicles and street furniture, in metres. Run with Blender in background mode."""
import sys
from math import cos, pi, sin
from pathlib import Path
from random import Random
from shutil import copyfile
from string import digits

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import layout


# Enamel of every car model: the original five first, then the body styles and the period repaints
# (black, oxblood, cream, slate, mustard, bottle green...). Linear RGB. Police cars have one look.
PAINTS = {
    'sedan': (0.028, 0.285, 0.24), 'pickup': (0.65, 0.20, 0.043), 'police': (0.018, 0.042, 0.093),
    'coupe': (0.61, 0.026, 0.036), 'delivery': (0.115, 0.219, 0.37),
    'taxi': (0.72, 0.43, 0.02), 'crates': (0.045, 0.19, 0.075), 'van': (0.60, 0.52, 0.33),
    'tram': (0.025, 0.16, 0.12),
    'sedan1': (0.012, 0.012, 0.015), 'sedan2': (0.20, 0.025, 0.035), 'sedan3': (0.62, 0.50, 0.30),
    'sedan4': (0.10, 0.17, 0.30), 'sedan5': (0.20, 0.19, 0.16),
    'coupe1': (0.70, 0.60, 0.38), 'coupe2': (0.025, 0.055, 0.19), 'coupe3': (0.05, 0.23, 0.08),
    'pickup1': (0.045, 0.19, 0.075), 'pickup2': (0.11, 0.20, 0.30), 'pickup3': (0.55, 0.38, 0.045),
    'crates1': (0.55, 0.38, 0.045), 'crates2': (0.22, 0.03, 0.04), 'crates3': (0.13, 0.19, 0.24),
    'delivery1': (0.22, 0.03, 0.04), 'delivery2': (0.045, 0.19, 0.075), 'delivery3': (0.55, 0.38, 0.045),
    'van1': (0.045, 0.19, 0.075), 'van2': (0.22, 0.03, 0.04), 'van3': (0.06, 0.12, 0.28),
}


def paint(name, rgb, metal=0.0, roughness=0.38):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    shader = mat.node_tree.nodes.get('Principled BSDF')
    shader.inputs['Base Color'].default_value = (*rgb, 1)
    shader.inputs['Metallic'].default_value = metal
    shader.inputs['Roughness'].default_value = roughness
    mat['rgb'] = rgb
    return mat


def finish(obj, material):
    obj.parent = chassis
    obj.data.materials.append(material)
    return obj


def block(center, size, material, radius=0.025):
    bpy.ops.mesh.primitive_cube_add(size=1, location=center)
    obj = finish(bpy.context.object, material)
    obj.dimensions = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    if radius:
        bevel = obj.modifiers.new('Rolled edge', 'BEVEL')
        bevel.width, bevel.segments = radius, 4
        bevel.harden_normals = True
    return obj


def disc(center, radius, depth, material, axis='y'):
    rotation = {'x': (0, pi / 2, 0), 'y': (pi / 2, 0, 0), 'z': (0, 0, 0)}[axis]
    bpy.ops.mesh.primitive_cylinder_add(vertices=40, radius=radius, depth=depth,
                                       location=center, rotation=rotation)
    obj = finish(bpy.context.object, material)
    edge = obj.modifiers.new('Rounded rim', 'BEVEL')
    edge.width, edge.segments = min(0.04, depth / 3, radius / 4), 3


def piping(points, radius, material):
    curve = bpy.data.curves.new('Trim', 'CURVE')
    curve.dimensions = '3D'
    curve.bevel_depth, curve.bevel_resolution = radius, 2
    line = curve.splines.new('POLY')
    line.points.add(len(points) - 1)
    for p, xyz in zip(line.points, points):
        p.co = (*xyz, 1)
    obj = bpy.data.objects.new('Trim', curve)
    bpy.context.collection.objects.link(obj)
    finish(obj, material)


def wheel(x, y, side, enamel):
    disc((x, y, 0.41), 0.41, 0.225, rubber)
    for offset, radius, material in ((0.11, 0.332, ivory), (0.124, 0.265, enamel),
                                     (0.14, 0.155, chrome), (0.16, 0.088, dark)):
        disc((x, y + side * offset, 0.41), radius, 0.035, material)


def wing(x, side, enamel):
    # Sweep a mudguard over the wheel, flaring down into the running board.
    end = 1 if x > 0 else -1
    profile = [(-0.87, 0.34), (-0.69, 0.43), (-0.56, 0.60)]
    for i in range(18):
        angle = 2.75 - 2.55 * i / 17
        profile.append((0.55 * cos(angle), 0.41 + 0.55 * sin(angle)))
    profile.append((0.67, 0.41))
    vertices = [(x + end * dx, side * y, z - drop) for dx, z in profile
                for y, drop in ((0.53, 0.02), (0.81, 0), (0.975, 0.065))]
    faces = [(i, i + 1, i + 4, i + 3) for i in range(len(vertices) - 3) if i % 3 != 2]
    mesh = bpy.data.meshes.new('Mudguard')
    mesh.from_pydata(vertices, [], faces)
    for face in mesh.polygons:
        face.use_smooth = True
    obj = bpy.data.objects.new('Mudguard', mesh)
    bpy.context.collection.objects.link(obj)
    finish(obj, enamel)
    solid = obj.modifiers.new('Pressed steel', 'SOLIDIFY')
    solid.thickness, solid.offset = 0.065, 0
    piping(vertices[2::3], 0.022, enamel)


def front(body):
    block((1.32, 0, 0.886), (1.57, 1.02, 0.69), body, 0.11)
    piping([(0.57, 0, 1.24), (2.07, 0, 1.24)], 0.022, chrome)
    block((2.09, 0, 0.83), (0.14, 0.86, 0.86), chrome, 0.065)
    block((2.16, 0, 0.83), (0.035, 0.73, 0.74), dark)
    for n in range(-3, 4):
        block((2.19, n * 0.095, 0.83), (0.035, 0.024, 0.68), chrome, 0.008)
    disc((2.04, 0, 1.28), 0.05, 0.09, brass, 'z')
    for side in (-1, 1):
        for n in range(7):
            block((0.88 + n * 0.115, side * 0.512, 1.02), (0.033, 0.025, 0.235), dark, 0.01)
        disc((1.99, side * 0.64, 1.00), 0.155, 0.26, chrome, 'x')
        disc((2.12, side * 0.64, 1.00), 0.12, 0.045, lamp, 'x')
        block((2.265, side * 0.48, 0.38), (0.10, 0.075, 0.28), chrome)


TRUCKS = ('pickup', 'delivery', 'crates', 'van')


def style_of(name):
    # `sedan3` is a repaint of the `sedan` body.
    return name.rstrip(digits)


def cabin(model, body):
    truck = model in TRUCKS
    police = model == 'police'
    rear = -0.52 if truck else (-1.15 if model == 'coupe' else -1.77)
    length, mid = 0.67 - rear, (0.67 + rear) / 2
    panel = ivory if police else body
    block((mid, 0, 0.80), (length, 1.47, 0.82), panel, 0.12)
    block((mid, 0, 1.39), (length - 0.09, 1.36, 0.57), glass, 0.10)
    block((mid, 0, 1.15), (length + 0.01, 1.49, 0.058), chrome)
    for side in (-1, 1):
        for x in (rear + 0.096, 0.572):
            block((x, side * 0.625, 1.415), (0.15, 0.16, 0.56), body)
        if not truck:
            for x in (-0.46, rear + 0.48):
                block((x, side * 0.685, 1.41), (0.085, 0.04, 0.5), body)
        for x in ([-0.37] if truck else [-0.32, -0.68]):
            block((x, side * 0.76, 1.027), (0.17, 0.05, 0.05), chrome)
        if police:
            disc((0.03, side * 0.74, 0.83), 0.22, 0.025, dark)
            disc((0.03, side * 0.76, 0.83), 0.16, 0.025, brass)
    block((0.627, 0, 1.41), (0.034, 0.04, 0.48), chrome)
    block((mid, 0, 1.658), (length + 0.09, 1.53, 0.078), dark)
    top = ivory if model == 'coupe' or police else body
    block((mid, 0, 1.74), (length + 0.05, 1.515, 0.19), top, 0.093)
    if model == 'taxi':
        taxi_fittings(mid, length, body)
    if police:
        disc((-0.10, 0, 1.86), 0.20, 0.08, chrome, 'z')
        disc((-0.10, 0, 1.99), 0.15, 0.22, red, 'z')


def taxi_fittings(mid, length, body):
    # Lit roof sign on a pedestal and a two-row chequered band along each flank.
    block((mid + 0.05, 0, 1.89), (0.12, 0.50, 0.09), dark)
    block((mid + 0.05, 0, 2.07), (0.32, 0.64, 0.27), ivory, 0.05)
    block((mid + 0.05, 0, 2.23), (0.36, 0.68, 0.045), dark)
    for side in (-1, 1):
        for n in range(16):
            x = 0.55 - n * 0.15
            for z, flip in ((0.99, 0), (1.07, 1)):
                block((x, side * 0.745, z), (0.15, 0.025, 0.08), dark if (n + flip) % 2 else ivory)


def van_box(body):
    # A pressed-steel box with a cream stripe, double doors and a rounded roof; no canvas or timber.
    block((-1.70, 0, 1.52), (2.35, 1.56, 1.13), body, 0.15)
    block((-1.70, 0, 2.12), (2.25, 1.44, 0.10), body, 0.05)
    # Cream vans carry a dark stripe, darker paints a cream one.
    band = dark if sum(body['rgb']) > 1.3 else ivory
    for side in (-1, 1):
        block((-1.70, side * 0.785, 1.40), (2.33, 0.035, 0.17), band)
        block((-1.70, side * 0.785, 1.11), (2.33, 0.03, 0.04), chrome)
    block((-2.89, 0, 1.55), (0.03, 1.40, 0.95), dark)
    for side in (-1, 1):
        block((-2.89, side * 0.18, 1.55), (0.04, 0.03, 0.93), chrome)
    block((-2.89, 0, 1.06), (0.06, 1.2, 0.05), chrome)


def crates_load():
    # Two layers of slatted crates and a sack, roped down over a low flatbed.
    for x, side, z, w, d, h, mat in ((-1.15, -1, 1.12, 0.62, 0.52, 0.55, timber), (-1.15, 1, 1.12, 0.62, 0.52, 0.55, canvas),
                                     (-1.85, -1, 1.12, 0.62, 0.52, 0.55, canvas), (-1.85, 1, 1.12, 0.62, 0.52, 0.55, timber),
                                     (-2.50, -1, 1.12, 0.6, 0.52, 0.55, timber), (-2.50, 1, 1.12, 0.6, 0.52, 0.55, timber),
                                     (-1.5, -1, 1.65, 0.62, 0.52, 0.5, timber), (-2.2, 1, 1.65, 0.6, 0.52, 0.5, canvas)):
        block((x, side * 0.30, z), (w, d, h), mat, 0.012)
        for dx in (-0.2, 0.2):
            block((x + dx, side * 0.30, z), (0.05, d + 0.03, h + 0.02), dark, 0.005)
    piping([(-0.8, -0.7, 1.1), (-0.8, 0.7, 1.1)], 0.02, dark)
    piping([(-2.7, -0.7, 1.1), (-2.7, 0.7, 1.1)], 0.02, dark)


def rear_body(model, body):
    if model in TRUCKS:
        tail = -2.78
        block((-1.66, 0, 0.68), (2.20, 1.52, 0.33), body)
        for n in range(-3, 4):
            block((-1.66, n * 0.192, 0.86), (2.03, 0.182, 0.065), timber, 0.01)
        if model != 'van':
            for side in (-1, 1):
                block((-1.66, side * 0.725, 0.966), (2.19, 0.09, 0.37), body)
                block((-1.66, side * 0.725, 1.16), (2.24, 0.135, 0.064), timber)
            block((-2.73, 0, 0.966), (0.085, 1.49, 0.37), body)
        if model == 'delivery':
            block((-1.70, 0, 1.42), (2.13, 1.46, 0.88), canvas, 0.13)
            for x in (-2.52, -1.70, -0.89):
                block((x, 0, 1.43), (0.066, 1.48, 0.91), timber)
        elif model == 'crates':
            crates_load()
        elif model == 'van':
            van_box(body)
    else:
        tail = -2.06
        block((-1.55, 0, 0.78), (1.00, 1.37, 0.67), body, 0.096)
        disc((-2.12, 0, 0.85), 0.40, 0.19, rubber, 'x')
        disc((-2.225, 0, 0.85), 0.292, 0.05, body, 'x')
        disc((-2.26, 0, 0.85), 0.134, 0.05, chrome, 'x')
        if model == 'taxi':
            # No spare here: a luggage rack over the boot lid instead.
            for y in (-0.5, 0.5):
                piping([(-1.25, y, 1.18), (-2.05, y, 1.18)], 0.02, chrome)
            piping([(-1.25, -0.5, 1.18), (-1.25, 0.5, 1.18)], 0.02, chrome)
    for side in (-1, 1):
        disc((tail, 0.60 * side, 0.66), 0.072, 0.08, red, 'x')


def build(model, body):
    enamel = dark if model in ('sedan', 'police', 'delivery', 'taxi', 'van') else body
    extra = 0.46 if model in TRUCKS else 0
    mid = -extra / 2
    block((mid, 0, 0.445), (4.22 + extra, 1.17, 0.27), rubber)
    for side in (-1, 1):
        block((mid, side * 0.775, 0.34), (1.95 + extra, 0.43, 0.106), enamel)
        block((mid, side * 0.98, 0.32), (1.89 + extra, 0.038, 0.048), chrome)
        for x in (-1.51 - extra, 1.51):
            wheel(x, 0.804 * side, side, body)
            wing(x, side, enamel)
    for x in (-2.32 - extra, 2.26):
        block((x, 0, 0.365), (0.15, 1.92, 0.142), chrome, 0.055)
    front(body)
    cabin(model, body)
    rear_body(model, body)


def prop_cylinder(center, radius, depth, material, vertices=24):
    bpy.ops.mesh.primitive_cylinder_add(vertices=vertices, radius=radius, depth=depth,
                                       location=center)
    obj = finish(bpy.context.object, material)
    bevel = obj.modifiers.new('Cast edges', 'BEVEL')
    bevel.width, bevel.segments = min(0.035, depth / 5, radius / 5), 3
    obj.modifiers.new('Weighted normals', 'WEIGHTED_NORMAL')
    return obj


def prop_sphere(center, scale, material, segments=20, rings=12):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=segments, ring_count=rings, location=center)
    obj = finish(bpy.context.object, material)
    obj.scale = scale
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    for face in obj.data.polygons:
        face.use_smooth = True
    return obj


def post(twin):
    # Stepped cast shoe, fluted pedestal and brass collars below the glass.
    for z, r, depth, mat in ((0.08, 0.24, 0.16, cast_iron), (0.49, 0.15, 0.72, cast_iron),
                             (0.89, 0.19, 0.10, prop_brass), (2.06, 0.079, 2.32, cast_iron),
                             (3.15, 0.13, 0.10, prop_brass)):
        prop_cylinder((0, 0, z), r, depth, mat)
    for i in range(8):
        a = i * pi / 4
        prop_cylinder((0.15 * cos(a), 0.15 * sin(a), 0.5), 0.025, 0.64, cast_iron, 8)
    for side in ((-1, 1) if twin else (0,)):
        x = side * 0.46
        z = 3.61 if twin else 3.25
        if twin:
            piping([(0, 0, 3.17), (0.7 * x, 0, z - 0.21), (x, 0, z)], 0.065, cast_iron)
            piping([(0, 0, 2.78), (0.72 * x, 0, 3.06), (x, 0, z)], 0.038, cast_iron)
        prop_cylinder((x, 0, z), 0.18, 0.14, cast_iron)
        prop_sphere((x, 0, z + 0.28), (0.23, 0.23, 0.29), prop_glass)
        prop_cylinder((x, 0, z + 0.55), 0.14, 0.065, cast_iron)
        prop_sphere((x, 0, z + 0.62), (0.06, 0.06, 0.085), prop_brass)


def crown(round_top):
    # One mesh of irregular, overlapping leaf sprays. Cluster them at branch
    # tips, not on a sphere: gaps between boughs survive palette reduction.
    rng = Random(45 if round_top else 71)
    vertices, faces, shades = [], [], []

    def spray(x, y, z, r):
        start = len(vertices)
        vertices.extend([(x, y, z + r), (x, y, z - r * 0.8)])
        angle = rng.random() * pi
        shade = rng.randrange(len(leaves))
        for i in range(6):
            a = angle + i * pi / 3
            width = r * rng.uniform(0.7, 1.35)
            vertices.append((x + width * cos(a), y + width * sin(a), z + rng.uniform(-0.4, 0.4) * r))
            u, v = start + 2 + i, start + 2 + (i + 1) % 6
            faces.extend([(start, u, v), (start + 1, v, u)])
            shades.extend([shade, shade])

    # Pruned oval, or a spreading vase with a low, rounded top.
    tiers = ([(8, 0.98, 2.87), (7, 1.04, 3.53), (5, 0.59, 3.96)] if round_top else
             [(8, 1.01, 2.62), (7, 0.80, 3.29), (5, 0.46, 3.90)])
    for count, reach, height in tiers:
        for i in range(count):
            a = 2 * pi * i / count + height + rng.uniform(-0.18, 0.18)
            x, y = reach * cos(a), reach * sin(a)
            z = height + rng.uniform(-0.13, 0.13)
            piping([(0, 0, z - 1.42), (x * 0.48, y * 0.48, z - 0.87), (x, y, z)], 0.056, bark)
            spray(x * 0.66, y * 0.66, z, 0.57)
            for _ in range(64):
                az, el = rng.random() * 2 * pi, rng.uniform(-pi / 2, pi / 2)
                r = rng.uniform(0.32, 0.56)
                u, v = x + r * cos(az) * cos(el), y + r * sin(az) * cos(el)
                w = z + r * sin(el)
                spray(u, v, w, 0.18)
                for _ in range(4):
                    spray(u + rng.uniform(-0.20, 0.20), v + rng.uniform(-0.20, 0.20),
                          w + rng.uniform(-0.14, 0.14), rng.uniform(0.055, 0.12))
    mesh = bpy.data.meshes.new('Leaf sprays')
    mesh.from_pydata(vertices, [], faces)
    for mat in leaves:
        mesh.materials.append(mat)
    for face, shade in zip(mesh.polygons, shades):
        face.material_index = shade
    obj = bpy.data.objects.new('Crown', mesh)
    bpy.context.collection.objects.link(obj)
    obj.parent = chassis


def tree(round_top):
    # Flush iron grate, open soil well and a flared root collar.
    prop_cylinder((0, 0, 0.025), 0.56, 0.05, cast_iron)
    prop_cylinder((0, 0, 0.05), 0.48, 0.03, dark)
    prop_cylinder((0, 0, 0.07), 0.27, 0.04, bark)
    for i in range(14):
        a = i * pi / 7
        piping([(r * cos(a), r * sin(a), 0.074) for r in (0.25, 0.52)], 0.025, zinc)
    bpy.ops.mesh.primitive_cone_add(vertices=10, radius1=0.18, radius2=0.10, depth=0.60,
                                    location=(0, 0, 0.34))
    finish(bpy.context.object, bark)
    piping([(0, 0, 0.48), (0.04, 0, 1.41), (0, 0, 2.07), (0, 0, 3.38)], 0.105, bark)
    crown(round_top)


def hydrant():
    # Cast standpipe with a bolted foot, two capped hose outlets and a
    # shallow bell bonnet. Keep the wrench nut distinct at street scale.
    enamel = paint('Oxide red', (0.53, 0.012, 0.008), 0.25, 0.5)
    prop_cylinder((0, 0, 0.05), 0.20, 0.10, cast_iron)
    prop_cylinder((0, 0, 0.43), 0.145, 0.72, enamel)
    for z, radius in ((0.13, 0.17), (0.72, 0.20)):
        prop_cylinder((0, 0, z), radius, 0.065, enamel)
    prop_sphere((0, 0, 0.76), (0.18, 0.18, 0.135), enamel)
    prop_cylinder((0, 0, 0.91), 0.067, 0.085, prop_brass, 6)
    disc((0, 0, 0.53), 0.105, 0.54, enamel, 'x')
    for sign in (-1, 1):
        disc((sign*0.26, 0, 0.53), 0.12, 0.055, cast_iron, 'x')
        disc((sign*0.30, 0, 0.53), 0.10, 0.065, enamel, 'x')
        block((sign*0.34, 0, 0.53), (0.06, 0.08, 0.08), prop_brass, 0.01)


def build_prop(name):
    if name.startswith('lamp'):
        post(name == 'lamp-twin')
    elif name.startswith('tree'):
        tree(name == 'tree-round')
    elif name == 'hydrant':
        hydrant()
    elif name == 'bin':
        prop_cylinder((0, 0, 0.57), 0.36, 1.14, zinc)
        for i in range(12):
            a = i * pi / 6
            prop_cylinder((0.36 * cos(a), 0.36 * sin(a), 0.57), 0.035, 0.92, zinc, 8)
        for z in (0.10, 1.09):
            prop_cylinder((0, 0, z), 0.40, 0.09, cast_iron)
        prop_sphere((0, 0, 1.15), (0.41, 0.41, 0.12), zinc)
        block((0, 0, 1.30), (0.25, 0.07, 0.10), cast_iron)


def tram(body):
    # Compact double-ended streetcar, cream window band, paired folding
    # doors and raised clerestory. The lit end is the direction of travel.
    block((0, 0, .38), (6.15, 1.74, .24), dark)
    block((0, 0, .79), (6.22, 1.98, .78), body, .12)
    block((0, 0, 1.12), (6.26, 2, .09), brass)
    block((0, 0, 1.54), (6.15, 1.94, .78), glass, .10)
    block((0, 0, 1.93), (6.24, 2, .19), ivory, .08)
    block((0, 0, 2.07), (6.30, 2.08, .15), cast_iron, .07)
    block((0, 0, 2.18), (4.9, 1.28, .15), timber)
    block((0, 0, 2.27), (5, 1.36, .11), zinc, .05)
    for side in (-1, 1):
        for i in range(-4, 5):
            block((i*.52, side*.97, 1.50), (.08, .06, .72), ivory)
        for end in (-1, 1):
            disc((end*1.86, side*.74, .30), .30, .14, dark)
            disc((end*1.86, side*.82, .30), .18, .04, zinc)
            block((end*2.51, side*.99, 1.12), (.72, .06, 1.51), timber)
            for half in (-1, 1):
                block((end*2.51+half*.17, side*1.03, 1.43), (.26, .05, .65), glass)
            block((end*2.51, side, .29), (.82, .31, .12), zinc)
            block((end*3.07, side*.38, 1.50), (.07, .07, .72), ivory)
        block((side*3.12, 0, .40), (.16, 1.88, .14), cast_iron)
        disc((side*3.12, 0, .83), .19, .10, brass, 'x')
        disc((side*3.18, 0, .83), .14, .04, lamp if side > 0 else red, 'x')


def remove_stamps(path):
    # Blender writes the date, render time and source filename even with no
    # visible stamp. Drop those ancillary chunks, retaining colour management,
    # compressed pixels and CRCs verbatim. Blender's Python needs no Pillow.
    data = path.read_bytes()
    clean = bytearray(data[:8])
    pos = 8
    while pos < len(data):
        end = pos + 12 + int.from_bytes(data[pos:pos+4], 'big')
        if data[pos+4:pos+8] not in (b'tEXt', b'tIME', b'eXIf'):
            clean.extend(data[pos:end])
        pos = end
    path.write_bytes(clean)


def rig(scene):
    scene.render.engine = 'CYCLES'
    scene.cycles.device = 'CPU'
    scene.cycles.seed = 0
    scene.cycles.samples = 12
    scene.cycles.use_denoising = False
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.max_bounces = 3
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGBA'
    scene.render.resolution_x, scene.render.resolution_y = 3 * layout.WIDTH, 3 * layout.HEIGHT
    scene.render.resolution_percentage = 100
    scene.view_settings.view_transform = 'AgX'
    scene.view_settings.exposure = -0.40
    scene.view_settings.look = 'AgX - Medium High Contrast'
    scene.world.color = (0.38, 0.43, 0.51)
    scene.world.use_nodes = False
    # Key from upper left; a broad cool fill keeps the grille visible against the tyres.
    for position, power, tint in [((-5, -3, 7), 1400, (1, 0.86, 0.69)),
                                  ((4, -2, 4), 380, (0.74, 0.87, 1))]:
        bpy.ops.object.light_add(type='AREA', location=position)
        obj = bpy.context.object
        obj.data.energy, obj.data.color, obj.data.size = power, tint, 4
        obj.rotation_euler = (-obj.location).to_track_quat('-Z', 'Y').to_euler()
    pitch = layout.PITCH
    rise = (layout.GROUND - layout.HEIGHT / 2) / (layout.SCALE * cos(pitch))
    bpy.ops.object.camera_add(location=(0, -12 * cos(pitch), rise + 12 * sin(pitch)),
                              rotation=(pi / 2 - pitch, 0, 0))
    scene.camera = bpy.context.object
    scene.camera.data.type = 'ORTHO'
    scene.camera.data.ortho_scale = layout.WIDTH / layout.SCALE


if __name__ == '__main__':
    output = Path(sys.argv[sys.argv.index('--') + 1]).resolve()
    output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Sky')
    rig(scene)
    rubber = paint('Tyre', (0.015, 0.014, 0.019), 0, 0.72)
    dark = paint('Lacquer', (0.018, 0.025, 0.041), 0.22, 0.26)
    glass = paint('Smoked glass', (0.055, 0.135, 0.188), 0.38, 0.16)
    chrome = paint('Nickel', (0.80, 0.83, 0.87), 0.78, 0.24)
    ivory = paint('Porcelain', (0.89, 0.81, 0.64))
    lamp = paint('Headlight', (1, 0.87, 0.48))
    brass = paint('Brass', (0.95, 0.54, 0.07), 0.35)
    red = paint('Ruby', (0.95, 0.012, 0.015), 0, 0.23)
    timber = paint('Oak', (0.42, 0.19, 0.066))
    canvas = paint('Canvas', (0.54, 0.41, 0.245), 0, 0.76)
    cast_iron = paint('Lamp iron', (0.055, 0.075, 0.065), 0.72, 0.3)
    prop_brass = paint('Lamp brass', (0.44, 0.28, 0.095), 0.68, 0.28)
    prop_glass = paint('Frosted glass', (0.82, 0.77, 0.53), 0.08, 0.2)
    bark = paint('Tree bark', (0.22, 0.105, 0.045), 0, 0.85)
    zinc = paint('Galvanized steel', (0.28, 0.31, 0.32), 0.55, 0.54)
    leaves = [paint('Leaves', colour, 0, 0.91) for colour in
              ((0.028, 0.058, 0.014), (0.072, 0.12, 0.018), (0.17, 0.19, 0.025), (0.04, 0.09, 0.034))]
    for name in layout.MODELS:
        if name not in layout.PROPS and name not in PAINTS:
            raise KeyError(f'no paint for {name}')
    for name in layout.MODELS:
        chassis = bpy.data.objects.new(name, None)
        bpy.context.collection.objects.link(chassis)
        if name in layout.PROPS:
            (x, y), _ = layout.PROPS[name]
            turns = 4
            build_prop(name)
        else:
            x, y = layout.WIDTH / 2, layout.GROUND
            body = paint(name, PAINTS[name], 0.18, 0.26)
            if name == 'tram':
                turns = 4
                tram(body)
            else:
                turns = layout.DIRECTIONS
                build(style_of(name), body)
        scene.camera.data.shift_x = (layout.WIDTH / 2 - x) / layout.WIDTH
        scene.camera.data.shift_y = (y - layout.GROUND) / layout.WIDTH
        for direction in range(layout.DIRECTIONS):
            path = output / layout.filename(name, direction)
            # Repeat the four street facings to fill the vehicle bank.
            if direction >= turns:
                copyfile(output / layout.filename(name, direction % turns), path)
                continue
            chassis.rotation_euler.z = (layout.tram_yaw(direction) if name == 'tram'
                                        else layout.yaw(direction * layout.DIRECTIONS // turns))
            scene.render.filepath = str(path)
            bpy.ops.render.render(write_still=True)
            remove_stamps(path)
        for obj in list(chassis.children) + [chassis]:
            bpy.data.objects.remove(obj, do_unlink=True)
