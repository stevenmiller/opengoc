# SPDX-License-Identifier: GPL-3.0-or-later
"""The three places behind the front end pages: a roulette table, a gangster's desk and a chalked pavement.

Desk coordinates as in props.py: +x right, +y down, +z up, 640 by 480 in view. Each place serves several
pages, so render.py and extension.py shoot it once and copy it.
"""
from math import cos, pi, sin, tau
from random import Random

import bpy
from mathutils import Vector

from office import props as t
from office.props import B, C, G, M, P, T, area, kit, lathe, ring

PLACES = {'main': 'casino', 'load': 'casino', 'lessons': 'casino',
          'new-game': 'den', 'details': 'den', 'scene-select': 'den', 'advanced': 'den', 'game-options': 'den', 'short': 'den',
          'hall': 'pavement', 'hall2': 'pavement'}


def grained(colour, dark, scale, stretch=(1, 1, 1), gloss=.6, bump=0.0, contrast=(.3, .72)):
    """A paint that wanders between two tones, with an optional nap."""
    mat = M(colour, gloss).copy()
    tree = mat.node_tree
    shader = tree.nodes['Principled BSDF']
    coords = tree.nodes.new('ShaderNodeTexCoord').outputs['Object']
    vec = tree.nodes.new('ShaderNodeVectorMath')
    vec.operation = 'MULTIPLY'
    vec.inputs[1].default_value = stretch
    tree.links.new(coords, vec.inputs[0])
    noise = tree.nodes.new('ShaderNodeTexNoise')
    noise.inputs['Scale'].default_value, noise.inputs['Detail'].default_value = scale, 6
    noise.inputs['Distortion'].default_value = .8
    tree.links.new(vec.outputs[0], noise.inputs['Vector'])
    ramp = tree.nodes.new('ShaderNodeValToRGB')
    for stop, where, hexa in zip(ramp.color_ramp.elements, contrast, (dark, colour)):
        stop.position = where
        stop.color = (*((int(hexa[i:i+2], 16)/255)**2.2 for i in (0, 2, 4)), 1)
    tree.links.new(noise.outputs['Fac'], ramp.inputs['Fac'])
    tree.links.new(ramp.outputs['Color'], shader.inputs['Base Color'])
    if bump:
        rough = tree.nodes.new('ShaderNodeBump')
        rough.inputs['Distance'].default_value, rough.inputs['Strength'].default_value = bump, .5
        tree.links.new(noise.outputs['Fac'], rough.inputs['Height'])
        tree.links.new(rough.outputs['Normal'], shader.inputs['Normal'])
    return mat


def stage(world, exposure):
    s = kit.rig()
    s.world.color = world
    s.cycles.samples, s.cycles.max_bounces = 24, 5
    s.render.resolution_x, s.render.resolution_y = 800, 600
    s.view_settings.exposure = exposure
    kit.camera((0, -4.6, 12), (0, 0, 0), 50)
    s.camera.data.type = 'ORTHO'
    s.camera.data.ortho_scale = 6.4
    t.prepare()
    return s


def sun(direction, energy, colour, angle=.03):
    data = bpy.data.lights.new('Sun', 'SUN')
    data.energy, data.color, data.angle = energy, colour, angle
    ob = bpy.data.objects.new('Sun', data)
    bpy.context.collection.objects.link(ob)
    ob.rotation_euler = Vector(direction).to_track_quat('-Z', 'Y').to_euler()


# ---------------------------------------------------------------- the casino

WHEEL = (0, 32, 15, 19, 4, 21, 2, 25, 17, 34, 6, 27, 13, 36, 11, 30, 8, 23, 10, 5, 24, 16, 33, 1, 20, 14, 31, 9, 22, 18,
         29, 7, 28, 12, 35, 3, 26)
RED = {1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36}


def wheel(p, x, y):
    """A deep walnut bowl, raked numbers and a turned brass spindle."""
    g = G(p, x, y)
    timber = grained('8a4a22', '3a160a', 3.2, (.5, 5, 1), .28)
    lathe(g, 0, 0, 0, [(118, 0), (136, 2), (142, 14), (142, 30), (138, 40), (130, 44), (122, 42), (118, 36), (112, 30), (100, 22), (0, 20)], timber, 128)
    ring(g, 0, 0, 44, 128, 1.2, t.bronze)
    ring(g, 0, 0, 34, 117, 1.6, t.gold)
    for i, number in enumerate(WHEEL):
        a, b = tau*(i-.46)/37, tau*(i+.46)/37
        paint = '0f7a34' if not number else 'a5161a' if number in RED else '121013'
        # The number slope, then the pocket below it.
        for r0, r1, z0, z1, shade in ((112, 88, 31, 25, paint), (86, 60, 23, 19, paint)):
            t.mesh(g, [(r0*cos(a), r0*sin(a), z0), (r0*cos(b), r0*sin(b), z0), (r1*cos(b), r1*sin(b), z1), (r1*cos(a), r1*sin(a), z1)],
                   [(0, 1, 2, 3)], M(shade, .4))
        c = tau*(i+.5)/37
        P(g, [(113*cos(c), 113*sin(c), 32), (60*cos(c), 60*sin(c), 21)], .6, t.gold)
        m = tau*i/37
        T(g, 101*cos(m), 101*sin(m), 29.4, number, 11, t.cream, m+pi/2)
    ring(g, 0, 0, 25, 87, 1, t.gold)
    lathe(g, 0, 0, 18, [(58, 2), (46, 8), (28, 13), (16, 15), (0, 16)], grained('6d3417', '2c1006', 4, (1, 6, 1), .25), 64)
    lathe(g, 0, 0, 33, [(15, 0), (12, 5), (7, 8), (6, 20), (10, 25), (10, 29), (6, 33), (5, 44), (9, 50), (9, 56), (5, 62), (0, 63)], t.bronze, 40)
    for i in range(4):
        a = i*tau/4 + .5
        P(g, [(6*cos(a), 6*sin(a), 56), (30*cos(a), 30*sin(a), 58)], 2.6, t.bronze)
        C(g, 32*cos(a), 32*sin(a), 54, 5, 8, t.gold, 2)
    lathe(g, 70, 24, 22, [(0, 0), (4, 2), (5, 5), (4, 8), (0, 10)], M('f6f1e4', .15), 20)


def layout_cloth(p):
    """The betting grid, printed on the felt and seen from the dealer's side."""
    g = G(p, 168, 338, .6, .44)
    line = M('c9cfa6', .8)

    def cell(x0, y0, x1, y1, inset=0):
        P(g, [(x0+inset, y0+inset, 0), (x1-inset, y0+inset, 0), (x1-inset, y1-inset, 0), (x0+inset, y1-inset, 0)], 1.05 if not inset else .5, line, True)
    left, wide = -270, 88
    for i, word in enumerate(('19 TO 36', 'ODD', None, None, 'EVEN', '1 TO 18')):
        cell(left+i*wide, -92, left+(i+1)*wide, -54)
        x = left+(i+.5)*wide
        if word:
            cell(left+i*wide, -92, left+(i+1)*wide, -54, 5)
            T(g, x, -73, .4, word, 16, line, pi)
        else:
            t.mesh(g, [(x-30, -73, .3), (x, -88, .3), (x+30, -73, .3), (x, -58, .3)], [(0, 1, 2, 3)], '15120f' if i == 2 else 'c01c1e')
    for i, word in enumerate(('3RD 12', '2ND 12', '1ST 12')):
        cell(left+i*2*wide, -54, left+(i+1)*2*wide, -16)
        T(g, left+(2*i+1)*wide, -35, .4, word, 17, line, pi)
    for col in range(12):
        for row in range(4):
            x0, y0 = left+44*col, -16+48*row
            cell(x0, y0, x0+44, y0+48)
            n = 36 - 3*col - row
            if row < 3:
                spot = C(g, x0+22, y0+24, .1, 17, .3, 'b01a1c' if n in RED else '141114', 0, 40)
                spot.scale.y = 1.24
                T(g, x0+22, y0+24, .7, n, 19, t.cream, pi)


def crystal(p, x, y):
    glass = M('cfe6da', .08, .05)
    glass.node_tree.nodes['Principled BSDF'].inputs['Transmission Weight'].default_value = .9
    g = G(p, x, y)
    lathe(g, 0, 0, 0, [(0, 0), (40, 0), (46, 5), (48, 20), (45, 24), (38, 22), (34, 8), (0, 6)], glass, 24)
    ring(g, 0, 0, 23, 45, 1.2, M('dff4e6', .15, .4))


def casino():
    from office import desk_props   # it imports the menu pages in turn
    s = stage((.016, .027, .022), -.42)
    sun((.86, .52, -.62), 3.3, (1, .84, .60), .04)
    area((-3.6, -2.4, 3.2), (.2, 0, 0), 60, (1, .80, .52), 1.6)
    area((1.2, 3.2, 3), (2, 1, 0), 26, (.72, .84, 1), 1.4)
    p = G(None, -320, -240)
    felt = grained('0d7a22', '064a12', 5, gloss=.95, bump=.012)
    B(p, 320, 240, -4, 1100, 900, 8, felt)
    layout_cloth(p)
    p = G(p, z=.8)
    wheel(p, 516, 126)
    yellow, red, blue = 'cfa246', 'b5181c', '1d466f'
    for x, y, n, colour in ((133, 118, 5, blue), (98, 112, 5, yellow), (114, 80, 5, red), (70, 198, 9, yellow), (156, 262, 5, yellow),
                            (311, 224, 5, red), (274, 234, 7, yellow), (288, 262, 9, blue), (447, 292, 6, red), (212, 356, 6, yellow),
                            (252, 364, 7, red), (4, 352, 8, yellow)):
        stack = G(p, x, y)
        stack.scale = (.92,)*3
        t.chips(stack, 0, 0, n, colour)
    for x, y, size, a in ((238, 100, .86, .9), (520, 398, 1.05, .5), (80, 434, 1.12, 2.3)):
        cup = G(p, x, y, 0, a)
        cup.scale = (size,)*3
        desk_props.coffee(cup)
    crystal(p, 24, 90)
    for x, y, a, z in ((262, 440, -.98, 0), (356, 440, -1.46, 0)):
        t.cash(p, x, y, a, z)
        t.cash(p, x+4, y-3, a-.05, 16)
    return s


# ---------------------------------------------------------------- the desk

def street_map(p):
    """A dark survey sheet with ochre streets, folded in quarters."""
    g = G(p, 142, 165, 1, .06)
    B(g, 0, 0, .5, 296, 176, 1, '39424a')
    road, minor = M('b1903e', .8), M('66623f', .8)
    rng = Random(12)
    for i in range(15):
        P(g, [(-140+20*i, -82, 1.1), (-140+20*i+rng.uniform(-4, 4), 82, 1.1)], .9 if i % 4 == 1 else .4, road if i % 4 == 1 else minor)
    for i in range(9):
        P(g, [(-142, -76+19*i, 1.15), (142, -76+19*i+rng.uniform(-5, 5), 1.15)], .9 if i % 3 == 1 else .4, road if i % 3 == 1 else minor)
    P(g, [(-142+4.8*i, 34*sin(i/14)-10, 1.2) for i in range(60)], 2.6, '59707c')
    for x in (-74, 0, 74):
        B(g, x, 0, 1.1, 1, 176, .3, '4d575f')


def dynamite(p):
    """A bound bundle of sticks leaning on an ice bucket."""
    g = G(p, 170, 78, 16, 1.25)
    g.rotation_euler.y = -.22
    paper, twine = M('5f1a12', .55, grit=60), M('1c1512', .7)
    for i, (y, z) in enumerate(((-26, 0), (-9, 0), (9, 0), (26, 0), (-17, 15), (0, 15), (17, 15))):
        axis = G(g, 0, y, z+9)
        axis.rotation_euler.y = pi/2
        C(axis, 0, 0, -54, 8.6, 108, paper, 1, 24)
        for end in (-55, 54):
            C(axis, 0, 0, end, 7.4, 1.4, 'a9855a', .3, 24)
        for k in range(-3, 4):
            ring(axis, 0, 0, 15*k, 8.9, .35, '3c0f0a')
    for x in (-26, 26):
        P(g, [(x, -36, 8), (x, -28, 26), (x, 0, 34), (x, 28, 26), (x, 36, 8)], 2.6, twine)


def bucket(p):
    g = G(p, 92, 52)
    silver = M('c9cbd0', .22, .86)
    lathe(g, 0, 0, 0, [(44, 0), (48, 3), (62, 66), (66, 70), (66, 74), (61, 74), (58, 66), (0, 60)], silver, 96)
    for z, r in ((70, 65), (24, 54), (60, 61.5)):
        ring(g, 0, 0, z, r, 1.5, M('8f8d8c', .3, .8))
    rng = Random(9)
    for _ in range(34):
        r, a = 52*rng.random()**.5, rng.random()*tau
        ice = B(g, r*cos(a), r*sin(a), 66+rng.random()*8, 19, 19, 17, M('dbe6ec', .12, .1), 4, rng.random()*2)
        ice.rotation_euler.x, ice.rotation_euler.y = rng.uniform(-.6, .6), rng.uniform(-.6, .6)
    bottle = G(g, -12, -12, 66)
    bottle.rotation_euler.x = .5
    green = M('0c3f20', .1, .2)
    lathe(bottle, 0, 0, 0, [(27, 0), (28, 40), (22, 58), (11, 70), (10, 96), (12, 98), (12, 104), (0, 105)], green, 48)
    lathe(bottle, 0, 0, 94, [(12.4, 0), (12.8, 14), (0, 15)], t.gold, 32)
    # A napkin wound round the neck of the bucket.
    for i in range(3):
        P(g, [(68*cos(a), 68*sin(a), 46-8*i+3*sin(5*a)) for a in (.3+k*.06 for k in range(38))], 4.6, 'd8d2c4')


def dossiers(p):
    """An open register under the blinds: faces, names and figures nobody can read."""
    board = G(p, 142, 336, 0, -.56)
    B(board, 14, 8, 4, 268, 212, 8, '5a0f0d', 2)
    B(board, 0, 0, 10, 256, 196, 5, 'd9c08c', 1)
    B(board, 0, 0, 13, 252, 192, .8, 'f0dcaa')
    B(board, 2, 0, 13.6, 2, 192, .5, '8b6b3d')
    rng = Random(77)
    for side in (-1, 1):
        for row in range(5):
            x, y = side*64-44, -74+36*row
            B(board, x, y, 14, 22, 26, .6, rng.choice(('6d4a30', '3c3a3d', '7d6a48')))
            head = C(board, x, y-2, 14.6, 6, .4, 'caa27c', 0, 20)
            head.scale.y = 1.25
            B(board, x, y+10, 14.6, 17, 7, .4, rng.choice(('1d2530', '53211a', '2a2a22')))
            for k in range(4):
                P(board, [(x+18, y-9+6*k, 14.2), (x+18+rng.uniform(26, 74), y-9+6*k, 14.2)], .6, '6b5638' if k else '7e211a')
        for x in (-1, 1):
            P(board, [(side*64+58*x, -88, 14.1), (side*64+58*x, 88, 14.1)], .4, 'a8463a')


def den():
    from office import desk_clutter, desk_props
    from office.render import sidearm
    s = stage((.024, .019, .026), -.55)
    # Low sun through a blind: hard amber bars running a little uphill.
    sun((.36, .62, -1), 7.5, (1, .63, .26), .035)
    for i in range(-4, 9):
        slat = B(None, 30, 42*0 + 330 - 84*i, 300, 1700, 45, 3, '2b1b14', 0, .055)
        slat.visible_camera = slat.visible_glossy = False
    area((1.0, 2.6, 2.4), (.7, 1.9, 0), 46, (1, .55, .45), .9)
    area((3.4, .6, 3), (1.5, -.2, 0), 34, (.80, .86, 1), 1.6)
    area((-3.4, 2.2, 3), (-2, 1.4, 0), 26, (.74, .84, 1), 1.4)
    p = G(None, -320, -240)
    mahogany = grained('7a2312', '2a0805', 2.4, (.35, 7, 1), .42)
    B(p, 320, 240, -9, 1100, 900, 18, mahogany, 0, -.04)
    street_map(p)
    bucket(p)
    dynamite(p)
    B(p, 352, 388, 2, 262, 204, 4, '6a100e', 2, .02)
    B(p, 336, 372, 5, 236, 190, 1.5, 'dcb064', .4, .015)
    dossiers(p)
    rng = Random(3)
    for x, y in ((272, 232), (284, 246), (296, 239), (322, 241), (277, 262), (262, 226), (250, 268)):
        a = rng.random()*tau
        case = G(p, x, y, 3, a)
        axis = G(case)
        axis.rotation_euler.y = pi/2
        lathe(axis, 0, 0, -6, [(0, 0), (2.4, 0), (2.4, 9), (1.4, 13), (0, 14)], t.gold, 16)
    sidearm(G(p, z=6), 250, 412, 2.02, .98)
    for x, y, a, n in ((412, 104, .16, 2), (482, 344, .62, 2), (528, 398, .74, 2), (572, 414, .55, 1), (592, 318, .98, 1)):
        lift = 34 if x == 528 else 0     # this one lies across its neighbours
        for k in range(n):
            t.cash(p, x+3*k, y-2*k, a+.08*k, lift+16*k)
    tray = G(p, 446, 214)
    tray.scale = (.86,)*3
    desk_props.ashtray(tray)
    paper = G(p, 588, 236, 1, .10)
    paper.scale = (.62,)*3
    desk_clutter.newspaper(paper)
    t.telephone(p, 636, 158, .5)
    lamp = G(p, 60, 0)
    t.lamp(lamp, 526, 20)
    return s


# ---------------------------------------------------------------- the pavement

def fallen_man():
    """Our own outline: a man on his side, one arm thrown up past his hat, one leg drawn in.

    Built limb by limb about the hips, then laid across the frame so that it runs off two edges.
    """
    body = [(-12, -98), (-44, -90), (-70, -150), (-98, -196), (-150, -214), (-160, -186), (-120, -168), (-98, -112),
            (-78, -60), (-52, -20),                                                        # the arm thrown up
            (-46, 34), (-66, 96), (-52, 168), (-74, 240), (-40, 250), (-14, 172), (-6, 108),    # the straight leg
            (34, 128), (86, 100), (138, 128), (150, 104), (92, 66), (44, 78), (36, 18),    # the bent leg
            (46, -30), (92, -10), (130, -44), (110, -66), (84, -46), (54, -86), (20, -98)]
    figure = [body[-1], *((4 + 30*cos(a), -128 + 36*sin(a)) for a in (.95 - .37*k for k in range(14))), body[0]]
    turn, size = 1.02, 1.55

    def lay(points):
        return [(330 + size*(x*cos(turn) - y*sin(turn)), 214 + size*(x*sin(turn) + y*cos(turn))) for x, y in points]
    return lay(body), lay(figure)


def pebbles(p):
    """River stones set in dark mortar. A handful of meshes, a few thousand places."""
    rng = Random(1931)
    B(p, 320, 240, -10, 1100, 900, 12, '17110d')
    tones = [M(c, .52, grit=30) for c in ('4a3426', '5b4433', '3a2a20', '6a5140', '4d2a22', '3f3b36', '57493c', '2f2621', '6b4a34', '474440', '70604c')]
    moulds = []
    for k in range(9):
        verts, faces = [], []
        n, rings = 12, 5
        warp = [rng.uniform(.82, 1.14) for _ in range(n)]
        for j in range(rings):
            a = pi/2*j/(rings-1)
            for i in range(n):
                b = tau*i/n
                verts.append((cos(a)*cos(b)*warp[i], cos(a)*sin(b)*warp[i], sin(a)))
        for j in range(rings-1):
            for i in range(n):
                faces.append((j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i))
        mesh = bpy.data.meshes.new(f'Pebble {k}')
        mesh.from_pydata([(x/100, y/100, z/100) for x, y, z in verts], [], faces)
        for face in mesh.polygons:
            face.use_smooth = True
        moulds.append(mesh)
    placed = []
    step = 11.5
    for row in range(-3, 48):
        for col in range(-4, 62):
            x = (col + .5*(row % 2) + rng.uniform(-.28, .28))*step
            y = (row + rng.uniform(-.26, .26))*step
            tone = rng.choice(tones)
            mesh = rng.choice(moulds).copy()
            mesh.materials.append(tone)
            ob = bpy.data.objects.new('Pebble', mesh)
            t.add(ob, p, x, y, 0, rng.random()*tau)
            size = rng.uniform(4.6, 8.4)
            ob.scale = (size*rng.uniform(1, 1.35), size*rng.uniform(.72, .98), rng.uniform(3, 6.6))
            ob.rotation_euler.x, ob.rotation_euler.y = rng.uniform(-.22, .22), rng.uniform(-.22, .22)
            placed.append(ob)
    return placed


def chalk(p):
    """Dry chalk drags over the stones: grains cling to the tops and miss the joints."""
    rng = Random(44)
    dust = M('aab4c8', .95, grit=80)
    for line in fallen_man():
        for (x0, y0), (x1, y1) in zip(line, line[1:]):
            length = ((x1-x0)**2 + (y1-y0)**2)**.5
            for i in range(int(length*2.3)):
                u = i/(length*2.3)
                x, y = x0+(x1-x0)*u+rng.gauss(0, 2.2), y0+(y1-y0)*u+rng.gauss(0, 2.2)
                B(p, x, y, 5.4+rng.random()*2, rng.uniform(1.6, 5.4), rng.uniform(1.4, 4), 1.6, dust, 0, rng.random()*3)


def shoes(p):
    """A man in evening shoes stands over the drawing; only his feet are in the light."""
    leather = M('0c0b0d', .16, .1)
    for x, y, a in ((470, 34, .42), (590, 62, .22)):
        g = G(p, x, y, 0, a)
        sole = [(0, 34), (13, 30), (18, 14), (15, -8), (13, -40), (0, -46), (-13, -40), (-14, -8), (-17, 14), (-12, 30)]
        for z, k in ((0, 1.06), (5, 1.0), (14, .92), (22, .74)):
            verts = [(u*k, v*k, z+h) for h in (0, 9) for u, v in sole]
            n = len(sole)
            t.mesh(g, verts, [tuple(range(n, 2*n)), *((i, (i+1) % n, n+(i+1) % n, n+i) for i in range(n))], leather)
        C(g, 0, -26, 18, 21, 260, M('0a0a0c', .8), 2)
        ring(g, 0, -24, 24, 20, 2.4, 'b9b6b4')


def submachine_gun(p):
    """The drum and barrel of a gun left on the ground, nearly in silhouette."""
    steel, wood = M('16181c', .32, .7), M('2a130a', .4)
    g = G(p, 60, 334, 10, .05)
    axis = G(g, -2, -34, 30)
    axis.rotation_euler.x = pi/2 - .3
    C(axis, 0, 0, -13, 42, 26, steel, 3, 64)
    C(axis, 0, 0, 13, 33, 2, M('2a2d33', .3, .7), 1, 64)
    B(axis, 6, 6, 15, 20, 20, 2, 'a8a396', 2)
    B(g, -34, 10, 12, 130, 20, 22, steel, 3)
    B(g, 82, 8, 14, 130, 7, 9, steel, 3)
    for i in range(14):
        B(g, 32+7*i, 8, 14, 3, 13, 13, steel, 1)
    B(g, 146, 7, 14, 10, 13, 14, steel, 2)
    B(g, 20, 26, 10, 24, 46, 14, wood, 5, .3)


def pavement():
    s = stage((.014, .017, .026), .3)
    sun((.80, .34, -.42), 3.2, (.92, .86, .84), .05)
    area((-2.6, 1.6, 2.6), (.4, 0, 0), 42, (1, .84, .66), 1.4)
    p = G(None, -320, -240)
    pebbles(p)
    chalk(p)
    shoes(p)
    submachine_gun(p)
    # The lamp does not reach the far corners.
    for x, y in ((610, 40), (30, 470)):
        gobo = B(p, x-150, y+70, 300, 230, 190, 2, '000000', 0, .3)
        gobo.visible_camera = False
    return s


def shoot(place, path):
    s = {'casino': casino, 'den': den, 'pavement': pavement}[place]()
    s.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    kit.motor.remove_stamps(path)
