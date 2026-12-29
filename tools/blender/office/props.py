# SPDX-License-Identifier: GPL-3.0-or-later
"""Still life modelling in projected desk coordinates: +x right, +y down, +z up.

G groups props, B makes a bevelled block, C a turned cylinder, P a wired
outline and T raised type. The desk shares the loading scenes' paints.
"""

from math import cos, pi, sin, tau
from random import Random

import bpy
from loading import render as kit
from mathutils import Vector

M = kit.material


def add(ob, parent, x, y, z, a=0):
    bpy.context.collection.objects.link(ob)
    ob.parent = parent
    ob.location = (x / 100, -y / 100, z / 100)
    ob.rotation_euler.z = -a
    return ob


def G(p, x=0, y=0, z=0, a=0):
    return add(bpy.data.objects.new("Group", None), p, x, y, z, a)


def B(p, x, y, z, w, d, h, m, r=0, a=0):
    ob = add(bpy.data.objects.new("Box", kit.cube((w / 100, d / 100, h / 100), kit.ink(m))), p, x, y, z, a)
    if r:
        b = ob.modifiers.new("Bevel", "BEVEL")
        b.width = r / 100
        b.segments = 5
        b.harden_normals = True
    return ob


def P(p, pts, r, m, loop=False):
    curve = bpy.data.curves.new("Line", "CURVE")
    curve.dimensions = "3D"
    curve.bevel_depth = r / 100
    curve.bevel_resolution = 3
    curve.use_fill_caps = True
    s = curve.splines.new("POLY")
    s.points.add(len(pts) - 1)
    s.use_cyclic_u = loop
    for t, q in zip(s.points, pts):
        t.co = (q[0] / 100, -q[1] / 100, q[2] / 100, 1)
    curve.materials.append(kit.ink(m))
    return add(bpy.data.objects.new("Line", curve), p, 0, 0, 0)


def ring(p, x, y, z, r, t, m):
    P(p, [(x + r * cos(i * tau / 96), y + r * sin(i * tau / 96), z) for i in range(96)], t, m, True)


def T(p, x, y, z, s, size, m, a=0):
    c = bpy.data.curves.new("Type", "FONT")
    c.body = str(s)
    c.align_x = "CENTER"
    c.align_y = "CENTER"
    c.size = size / 100
    c.materials.append(kit.ink(m))
    c.extrude = 0.0005
    return add(bpy.data.objects.new("Type", c), p, x, y, z, a)


def mesh(p, v, f, m, x=0, y=0, z=0):
    d = bpy.data.meshes.new("Prop")
    d.from_pydata([(a / 100, -b / 100, c / 100) for a, b, c in v], [], f)
    d.materials.append(kit.ink(m))
    return add(bpy.data.objects.new("Prop", d), p, x, y, z)


def lathe(p, x, y, z, profile, m, n=64):
    v = [(r * cos(i * tau / n), r * sin(i * tau / n), h) for r, h in profile for i in range(n)]
    f = [
        (j * n + i, (j + 1) * n + i, (j + 1) * n + (i + 1) % n, j * n + (i + 1) % n)
        for j in range(len(profile) - 1)
        for i in range(n)
    ]
    ob = mesh(p, v, f, m, x, y, z)
    for t in ob.data.polygons:
        t.use_smooth = True
    return ob


def C(p, x, y, z, r, h, m, b=0, n=64):
    b = min(b, h * 0.45, r * 0.48)
    return lathe(p, x, y, z, [(0, 0), (r - b, 0), (r, b), (r, h - b), (r - b, h), (0, h)], m, n)


def wood():
    color = "7d381c"
    mat = M(color, 0.33, 0.05)
    t = mat.node_tree
    noise = t.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 2.7
    noise.inputs["Detail"].default_value = 5
    noise.inputs["Distortion"].default_value = 1.4
    coord = t.nodes.new("ShaderNodeTexCoord")
    vec = t.nodes.new("ShaderNodeVectorMath")
    vec.operation = "MULTIPLY"
    vec.inputs[1].default_value = (0.4, 8, 3)
    t.links.new(coord.outputs["Object"], vec.inputs[0])
    t.links.new(vec.outputs[0], noise.inputs[0])
    r = t.nodes.new("ShaderNodeValToRGB")
    r.color_ramp.elements[0].position = 0.25
    r.color_ramp.elements[0].color = (0.05, 0.013, 0.006, 1)
    r.color_ramp.elements[1].position = 0.76
    r.color_ramp.elements[1].color = (0.38, 0.15, 0.042, 1)
    t.links.new(noise.outputs[0], r.inputs[0])
    t.links.new(r.outputs[0], t.nodes["Principled BSDF"].inputs[0])
    return mat


def prepare():
    """The studio resets Blender between scenes. Recreate all material handles."""
    global rng, gold, bronze, walnut, black, cream
    rng = Random(27)
    gold = M("efba5c", 0.24, 0.78)
    bronze = M("b47132", 0.3, 0.72)
    walnut = wood()
    black = M("18191e", 0.24, 0.33)
    cream = M("fff2ce", 0.47)


def card(p, x, y, a, z, v, red):
    g = G(p, x, y, z, a)
    col = "b72324" if red else "11161c"
    B(g, 0, 0, 0.6, 68, 98, 1.2, cream, 0.59)
    pts = [
        (
            sin(i * tau / 64) ** 3,
            (
                13 * cos(i * tau / 64)
                - 5 * cos(2 * i * tau / 64)
                - 2 * cos(3 * i * tau / 64)
                - cos(4 * i * tau / 64)
            )
            / 16,
        )
        for i in range(64)
    ]
    for ang in (0, pi):
        q = G(g, a=ang)
        T(q, -26, -38, 1.28, v, 15, col)
        mesh(
            q, [(-26 + u * 4, -25 + w * 4 * (1 if not red else -1), 1.33) for u, w in pts], [tuple(range(64))], col
        )
        if not red:
            B(q, -26, -21, 1.28, 2.6, 3, 0.1, col)
    for dx, dy, s in (
        [(0, 0, 18)]
        if v == "A"
        else [(i * 14, j * 22, 7) for i in (-1, 1) for j in (-1, 1)] + ([(0, 0, 7)] if v == 5 else [])
    ):
        if not red:
            B(g, dx, dy + s * 0.83, 1.28, s * 0.55, s * 0.7, 0.1, col)
        mesh(g, [(dx + u * s, dy + w * s * (1 if not red else -1), 1.33) for u, w in pts], [tuple(range(64))], col)


def cash(p, x, y, a, z=0):
    g = G(p, x, y, z, a)
    green = "355b43"
    paper = "d9d2a1"
    for i in range(9):
        B(
            g,
            0,
            0,
            i * 1.6 + 0.8,
            128,
            59,
            1.6,
            paper if i % 2 == 0 else "90896b",
            0.44,
            rng.uniform(-0.025, 0.025),
        )
    for dx in (-1, 1):
        for dy in (-1, 1):
            C(g, dx * 50, dy * 17, 14.5, 8, 0.2, green)
            T(g, dx * 50, dy * 17, 14.8, "10", 8, cream)
            ring(g, dx * 50, dy * 17, 14.86, 7, 0.3, cream)
    for h in (0, 2, 4):
        u, v = 61 - h, 27 - h
        P(g, [(-u, -v, 14.51), (u, -v, 14.51), (u, v, 14.51), (-u, v, 14.51)], 0.35, green, True)
    for i in (-1, 1):
        T(g, i * 34, 0, 14.64, "TEN", 6, green)
        T(g, i * 34, 6, 14.65, "DOLLARS", 3.1, green)
        for j in range(12):
            P(g, [(i * 14, -12 + j * 2, 14.51), (i * (26 + 6 * abs(j - 6) / 6), -12 + j * 2, 14.51)], 0.34, green)
    B(g, 0, 0, 7.8, 23, 60, 15.6, "c9934a", 0.56)
    B(g, 0, 0, 15.66, 19, 60, 0.13, "f4dd90")


def chips(p, x, y, n, color):
    for i in range(n):
        g = G(p, x + rng.uniform(-0.65, 0.65), y + rng.uniform(-0.55, 0.55), i * 3.5, rng.random() * 2)
        C(g, 0, 0, 0, 17.5, 3.5, color, 0.34, 40)
        for j in range(8):
            a = j * pi / 4
            B(g, 15.17 * cos(a), 15.17 * sin(a), 1.75, 4.74, 5, 3.6, cream, 0.22, a)
        if i == n - 1:
            C(g, 0, 0, 3.5, 11, 0.2, cream)
            ring(g, 0, 0, 3.77, 9, 0.55, gold)
            T(g, 0, 0, 3.8, "25", 10, color)


def ledger(p, left, top, a):
    g = G(p, left, top, 0, a)
    B(g, 0, 0, 4, 176, 218, 8, "321c18", 3)
    B(g, 0, 0, 9, 165, 208, 6, "dbc694", 2)
    B(g, 0, 0, 12.2, 162, 206, 0.4, "fff0cb")
    T(g, 0, -83, 12.48, "ACCOUNTS", 13, "76421f")
    for i in range(13):
        y = -65 + i * 12
        P(g, [(-73, y, 12.44), (73, y, 12.44)], 0.28, "857f6c")
        if i < 9:
            T(g, 51, y + 6, 12.55, f"{rng.randrange(10, 145)}.{rng.randrange(100):02}", 6, "484342")
    for x in (-60, 30, 65):
        P(g, [(x, -65, 12.44), (x, 90, 12.44)], 0.3, "963930")
    g = G(g, 17, 20, 17, 0.91)
    B(g, 0, 0, 0, 8, 110, 8, black, 3.8)
    B(g, 0, -50, 0, 9, 5, 9, gold, 1)
    B(g, 0, -36, 4, 2, 24, 1, gold)
    B(g, 0, 9, 0, 9, 3, 9, gold)
    B(g, 0, 59, 0, 4, 10, 3, gold, 1)


def telephone(p, left, top, angle, *, loop=False):
    g = G(p, left, top, 0, angle)
    B(g, 0, 0, 13, 131, 121, 26, black, 12)
    C(g, 0, 15, 22, 51, 12, black, 5)
    C(g, 0, 15, 33, 44, 2, gold, 0.6)
    C(g, 0, 15, 35, 41, 2, black)
    C(g, 0, 15, 37, 19, 2, gold, 0.7)
    C(g, 0, 15, 39, 15, 1, cream)
    ring(g, 0, 15, 40.15, 12, 0.42, bronze)
    for i in range(10):
        a = -0.4 - i * 0.565
        x, y = 31 * cos(a), 15 + 31 * sin(a)
        C(g, x, y, 37, 7.2, 2, gold)
        C(g, x, y, 39, 6, 0.3, black)
        T(g, x, y, 39.53, (i + 1) % 10, 7.6, cream)
    for x in (-62, 62):
        C(g, x, -35, 16, 22, 13, black, 4)
        C(g, x, -35, 29, 21, 3, gold)
        C(g, x, -35, 32, 21, 27, black, 11)
    B(g, 0, -35, 47, 128, 20, 15, black, 7)
    if loop:
        # The loose desk set needs the whole cord in frame, returning to the base.
        P(g, [(62, -35, 44), (84, -34, 30), (91, -27, 12), (92, -16, 4),
              (89, -5, 4), (82, -1, 4), (77, -4, 4), (76, -12, 5),
              (79, -41, 7), (75, -58, 5), (67, -69, 4), (54, -72, 4),
              (41, -68, 6), (35, -57, 9)], 3.1, black)
    else:
        P(g, [(62 + 119 * j / 60, -34 + 32 * sin(j / 21), 45 - 33 * sin(j / 49)) for j in range(61)], 3.7, black)


def lamp(p, x, y):
    g = G(p, x, y, 0, -0.22)
    C(g, 0, 0, 0, 51, 9, gold, 4)
    C(g, 0, 0, 9, 44, 7, bronze, 2)
    C(g, 0, 0, 16, 27, 13, gold, 6)
    C(g, 0, 0, 29, 7, 67, gold, 2)
    for sign in (-1, 1):
        P(g, [(0, 0, 53), (45 * sign, 0, 55), (81 * sign, 14, 77), (89 * sign, 45, 89)], 4, gold)
        C(g, 86 * sign, 45, 85, 6, 9, gold, 3)
    q = G(g, 0, 45, 87)
    q.rotation_euler.x = 0.22
    B(q, 0, 0, 0, 160, 69, 51, M("08804d", 0.17, 0.28, 0.32), 22)
    B(q, 0, 2, -15, 162, 70, 4, gold, 1.9)
    B(q, 0, 3, -17, 158, 70, 3, M("fff1a4", light=4), 1)
    kit.light(
        ((x - 330) / 100, (240 - y - 70) / 100, 0.6),
        92,
        (1, 0.69, 0.28),
        0.28,
        ((x - 292) / 100, (240 - y - 144) / 100, 0),
        2.4,
    )


def ice(p, x, y, top, size, a, tilt=(.16, -.12)):
    """A part-melted cube afloat, its corners rounded off and its upper face `top` above the desk.

    Most of it is under the surface. The drink shows through it, clearest at the rim; the heart is frosted with
    trapped air, and the wet edges towards the lamp shine.
    """
    body = M('f3e6cf', .2)
    tree = body.node_tree
    shader = tree.nodes['Principled BSDF']
    shader.inputs['IOR'].default_value = 1.2
    # White air in the middle, clear ice round it, broken up by a coarse noise.
    where, noise = tree.nodes.new('ShaderNodeTexCoord'), tree.nodes.new('ShaderNodeTexNoise')
    noise.inputs['Scale'].default_value, noise.inputs['Detail'].default_value = 14, 5
    reach, mix, ramp = tree.nodes.new('ShaderNodeVectorMath'), tree.nodes.new('ShaderNodeMath'), tree.nodes.new('ShaderNodeMapRange')
    reach.operation, mix.operation = 'LENGTH', 'MULTIPLY_ADD'
    mix.inputs[1].default_value = size/100*.55
    ramp.inputs['From Min'].default_value, ramp.inputs['From Max'].default_value = size/100*.42, size/100*.92
    ramp.inputs['To Min'].default_value, ramp.inputs['To Max'].default_value = .28, .94
    link = tree.links.new
    link(where.outputs['Object'], reach.inputs[0])
    link(where.outputs['Object'], noise.inputs['Vector'])
    link(noise.outputs['Fac'], mix.inputs[0])
    link(reach.outputs['Value'], mix.inputs[2])
    link(mix.outputs[0], ramp.inputs['Value'])
    link(ramp.outputs[0], shader.inputs['Transmission Weight'])
    q = G(p, x, y, top-size/2, a)
    q.rotation_euler.x, q.rotation_euler.y = tilt
    B(q, 0, 0, 0, size, size*.94, size, body, size*.17)
    h, r, wet = size/2, size*.2, M('fff6e4', .1, 0, .3)
    d = h*.94
    P(q, [(-h+1.2, d-r, h-1.6), (-h+1.2, -d+r, h-1.6), (-h+r*.5, -d+r*.5, h-1.4), (-h+r, -d+1.2, h-1.6), (h-r, -d+1.2, h-1.6)], .5, wet)


def drink(p, x, y):
    g = G(p, x, y)
    C(g, 0, 0, 0, 65, 5, walnut, 2)
    ring(g, 0, 0, 5, 58, 1.3, gold)
    glass = M("d5edff", 0.09, 0.05)
    bs = glass.node_tree.nodes["Principled BSDF"]
    bs.inputs["Transmission Weight"].default_value = 0.94
    lathe(g, 0, 0, 5, [(0, 0), (43, 0), (47, 5), (49, 68), (48, 70), (45, 70), (44, 12), (0, 12)], glass, 16)
    C(g, 0, 0, 17, 44, 29, M("a13a08", 0.115, 0.3, 0.17), 1, 32)
    ring(g, 0, 0, 46, 42, 0.9, M("f49729", 0.2, 0.1, 0.5))
    ring(g, 0, 0, 75, 47, 1.1, M("f4e6bf", 0.16, 0.61))
    for i in range(3):
        a = i * 2.094
        ice(g, 19 * cos(a), 19 * sin(a), 52, 26, a + 0.32)


def area(pos, aim, power, color, size):
    ob = bpy.data.objects.new("Softbox", bpy.data.lights.new("Softbox", "AREA"))
    bpy.context.collection.objects.link(ob)
    ob.location = pos
    ob.rotation_euler = (Vector(aim) - Vector(pos)).to_track_quat("-Z", "Y").to_euler()
    ob.data.energy = power
    ob.data.color = color
    ob.data.shape = "RECTANGLE"
    ob.data.size = size
    ob.data.size_y = size * 0.53
