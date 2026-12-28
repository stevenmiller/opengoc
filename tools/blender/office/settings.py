# SPDX-License-Identifier: GPL-3.0-or-later
"""The three places behind the front end pages: a roulette table, a gangster's desk and a chalked pavement.

Desk coordinates as in props.py: +x right, +y down, +z up, 640 by 480 in view. Each place serves several
pages, so render.py and extension.py shoot it once and copy it.
"""
from math import atan2, cos, pi, sin, tau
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


def stage(world, exposure, view=None):
    s = kit.rig()
    s.world.color = world
    s.cycles.samples, s.cycles.max_bounces = 24, 5
    s.render.resolution_x, s.render.resolution_y = 800, 600
    s.view_settings.exposure = exposure
    kit.camera((0, -4.6, 12), (0, 0, 0), 50)
    if view:
        # A real lens, leaning over the near edge. The middle of the picture keeps its scale.
        lean, reach = view
        s.camera.location = (0, -reach*sin(lean), reach*cos(lean))
        s.camera.rotation_euler = (lean, 0, 0)
        s.camera.data.lens = s.camera.data.sensor_width*reach/6.4
    else:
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

RED = {1, 3, 5, 7, 9, 12, 14, 16, 18, 19, 21, 23, 25, 27, 30, 32, 34, 36}
VIEW = .57, 7.6      # how far the lens leans, in radians, and how far off it is


def spot(x, y, z=0):
    """Where on the table a pixel of the 640 by 480 picture lands, in desk units, and the size of a unit there."""
    lean, reach = VIEW
    u, v = (x-320)/100/reach, (240-y)/100/reach
    # The ray in the frame of the table: right, away from the viewer, up.
    away, up = sin(lean) + v*cos(lean), v*sin(lean) - cos(lean)
    k = (z/100 - reach*cos(lean))/up
    return 320 + 100*k*u, 240 - 100*(k*away - reach*sin(lean)), reach/k


def put(p, x, y, size, turn=0, z=0):
    """A group by the pixel it stands on, at the size it should print."""
    u, v, near = spot(x, y, z)
    g = G(p, u, v, z, turn)
    g.scale = (size/near,)*3
    return g


def notes(p, seed):
    """A banded block of our own used ten-dollar notes, engraved in dull green."""
    rng = Random(seed)
    old, edge, green, band = M('a89c6c', .85), M('6e6748', .9), M('3f5236', .85), M('86561f', .7)
    for i in range(9):
        B(p, 0, 0, 1.7*i+.8, 128, 57, 1.7, old if i % 2 == 0 else edge, .4, rng.uniform(-.03, .03))
    top = G(p, 0, 0, 15.4)
    pale = M('8d8a62', .85)
    B(top, 0, 0, 0, 118, 48, .5, green)
    B(top, 0, 0, .3, 112, 42, .5, pale)
    for x in (-1, 1):
        for y in (-1, 1):
            C(top, 48*x, 16*y, .4, 7, .4, green, 0, 24)
            T(top, 48*x, 16*y, .9, '10', 7, old)
        for k in range(9):
            P(top, [(x*17, -14+3.5*k, .7), (x*(34+5*sin(k)), -14+3.5*k, .7)], .5, green)
    face = C(top, 0, 0, .5, 14, .3, green, 0, 40)
    face.scale.y = 1.2
    face = C(top, 0, -1, .8, 7, .2, old, 0, 30)
    face.scale.y = 1.3
    B(top, 21, 0, .8, 17, 58, 1, band)
    B(p, 21, 0, 8, 17, 59, 15.8, band, .4)


def turned(colour, dark, rings=7):
    """Wood from the lathe: the figure runs round with the turning."""
    mat = grained(colour, dark, 3, (1, 1, 1), .3)
    tree = mat.node_tree
    wave = tree.nodes.new('ShaderNodeTexWave')
    wave.wave_type, wave.rings_direction = 'RINGS', 'Z'
    wave.inputs['Scale'].default_value, wave.inputs['Distortion'].default_value = rings, 2.6
    wave.inputs['Detail'].default_value, wave.inputs['Detail Scale'].default_value = 4, 1.2
    ramp = next(n for n in tree.nodes if n.type == 'VALTORGB')
    tree.links.new(tree.nodes.new('ShaderNodeTexCoord').outputs['Object'], wave.inputs['Vector'])
    tree.links.new(wave.outputs['Fac'], ramp.inputs['Fac'])
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[1].position = -.0, 1
    return mat


def wheel(p, x, y, size):
    """A deep turned bowl. Plain wedges run down to a tall bronze spindle; the rim keeps most of them in the dark."""
    g = G(p, x, y)
    g.scale = (size,)*3
    timber = turned('834519', '65310f')
    lathe(g, 0, 0, 0, [(134, 0), (147, 3), (152, 12), (150, 22), (153, 26), (154, 38), (150, 50), (142, 58), (131, 60), (121, 56),
                       (114, 47), (111, 38)], timber, 160)
    lathe(g, 0, 0, 0, [(111, 38), (109, 24), (107, 16)], turned('6d3717', '3c190a'), 160)
    ring(g, 0, 0, 17, 107.6, 1.1, t.bronze)
    g = G(g, z=-17)
    for i in range(38):
        a, b = tau*(i+.03)/38, tau*(i+.97)/38
        paint = '12803a' if i == 26 else 'b3181c' if i % 2 else '0d0b0c'
        t.mesh(g, [(107*cos(a), 107*sin(a), 33), (107*cos(b), 107*sin(b), 33), (62*cos(b), 62*sin(b), 21), (62*cos(a), 62*sin(a), 21),
                   (24*cos(b), 24*sin(b), 16), (24*cos(a), 24*sin(a), 16)], [(3, 2, 1, 0), (5, 4, 2, 3)], M(paint, .7))
        c = tau*i/38
        P(g, [(107*cos(c), 107*sin(c), 34), (62*cos(c), 62*sin(c), 22), (26*cos(c), 26*sin(c), 17)], .7, t.bronze)
    ring(g, 0, 0, 22.5, 62, .7, t.bronze)
    dark = M('5a4833', .27, .78)
    g = G(g, z=14)
    g.scale = (1.02, 1.02, 1.2)
    lathe(g, 0, 0, 0, [(34, 0), (33, 4), (27, 7), (26, 11), (22, 13), (22, 17), (19, 19), (19, 23), (16, 26), (12.5, 37), (9.5, 52), (8, 66), (9.5, 70),
                        (11.5, 76), (11.5, 83), (8, 90), (4.5, 93), (4, 96), (6.5, 99), (7, 104), (4, 109), (0, 110)], dark, 56)
    for i in range(4):
        a = i*tau/4 + .22
        P(g, [(8*cos(a), 8*sin(a), 79), (37*cos(a), 37*sin(a), 79)], 1.7, dark)
        for r, w in ((20, 2.6), (24, 2.2), (39, 5)):
            lathe(g, r*cos(a), r*sin(a), 79-w, [(0, 0), (.7*w, .3*w), (w, w), (.7*w, 1.7*w), (0, 2*w)], dark, 20)


def layout_cloth(p):
    """The betting grid, printed on the felt and seen from the dealer's side."""
    # Laid out from two marks: the middle of the first box and of the fifth.
    (x0, y0, _), (x1, y1, _) = spot(40, 203), spot(330, 312)
    size, turn = ((x1-x0)**2 + (y1-y0)**2)**.5/352, atan2(y1-y0, x1-x0)
    g = G(p, x0 + size*(226*cos(turn) - 73*sin(turn)), y0 + size*(226*sin(turn) + 73*cos(turn)), .6, turn)
    g.scale = (size,)*3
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
                disc = C(g, x0+22, y0+24, .1, 17, .3, 'b01a1c' if n in RED else '141114', 0, 40)
                disc.scale.y = 1.24
                T(g, x0+22, y0+24, .7, n, 19, t.cream, pi)


def crystal(p, x, y):
    glass = M('cfe6da', .08, .05)
    glass.node_tree.nodes['Principled BSDF'].inputs['Transmission Weight'].default_value = .9
    g = G(p, x, y)
    lathe(g, 0, 0, 0, [(0, 0), (40, 0), (46, 5), (48, 20), (45, 24), (38, 22), (34, 8), (0, 6)], glass, 24)
    ring(g, 0, 0, 23, 45, 1.2, M('dff4e6', .15, .4))


def swirl(cup):
    """The lamp in the coffee: amber folds sliding over a dark surface."""
    mat = grained('9a4a18', '1c0a05', 3.4, (1, 2.1, 1), .3, contrast=(.46, .66))
    noise = next(n for n in mat.node_tree.nodes if n.type == 'TEX_NOISE')
    noise.inputs['Distortion'].default_value, noise.inputs['Detail'].default_value = 3.2, 2
    C(cup, 0, 0, 55.4, 35, .3, mat, 0, 96)


def stack(p, n, colour):
    """Worn clay counters: dark and pale round the edge, a plain dull face."""
    rng = Random(n)
    face, pale, dark = M(colour, .7), M('b9ae88', .75), M('17130f', .7)
    for i in range(n):
        g = G(p, rng.uniform(-1, 1), rng.uniform(-1, 1), 3.6*i, rng.random()*2)
        C(g, 0, 0, 0, 16.8, 3.5, face if colour != 'c79a3a' else dark, .4, 40)
        for j in range(8):
            a = j*pi/4
            B(g, 14.9*cos(a), 14.9*sin(a), 1.75, 4.2, 6, 3.62, pale, .2, a)
        if i == n-1:
            C(g, 0, 0, 3.5, 12, .25, face, 0, 40)
            ring(g, 0, 0, 3.8, 9.4, .5, pale)
            ring(g, 0, 0, 3.8, 4, .4, dark)


def casino():
    from office import desk_props   # it imports the menu pages in turn
    s = stage((.010, .016, .013), -.35, VIEW)
    # The only lamp stands low beyond the near left corner: long shadows to the far right.
    sun((.84, .46, -.40), 4.4, (1, .82, .56), .03)
    area((-3.0, -3.2, 3.4), (-.6, -1.6, 0), 40, (1, .80, .52), 1.2)
    area((3.4, 3.2, 3), (2, 1, 0), 5, (.80, .84, .9), 1.4)
    p = G(None, -320, -240)
    felt = grained('0a6a1c', '05440f', 5, gloss=.95, bump=.012)
    B(p, 320, 140, -4, 1700, 1500, 8, felt)
    layout_cloth(p)
    p = G(p, z=.8)

    def stand(*place):
        return put(p, *place)
    u, v, near = spot(523, 136)
    wheel(p, u, v, .985/near)
    yellow, red, blue = 'c79a3a', 'b5181c', '1d466f'
    for x, y, n, colour in ((133, 122, 6, blue), (99, 121, 7, yellow), (114, 91, 7, red), (71, 212, 10, yellow), (156, 268, 7, yellow),
                            (311, 230, 7, red), (274, 244, 8, yellow), (288, 280, 9, blue), (447, 297, 8, red), (214, 366, 9, yellow),
                            (252, 371, 9, red), (2, 362, 9, yellow)):
        stack(stand(x, y, .88), n, colour)
    for x, y, size, a in ((232, 100, .94, .9), (512, 392, 1.04, .5), (78, 432, 1.10, 2.3)):
        cup = stand(x, y, size, a)
        desk_props.coffee(cup)
        swirl(cup)
    crystal(stand(34, 96, 1), 0, 0)
    for x, y, a in ((262, 446, -.98), (359, 450, -1.50)):
        g = stand(x, y, .98)
        notes(G(g, 0, 0, 0, a), x)
        notes(G(g, 4, -3, 16, a-.05), y)
    return s


# ---------------------------------------------------------------- the desk

def street_map(p):
    """A dark survey sheet with ochre streets, folded in quarters."""
    g = put(p, 143, 163, 1, .10)
    B(g, 0, 0, .5, 262, 178, 1, '6c6a58')
    B(g, 0, 0, 1, 252, 168, .3, '30373a')
    road, minor = M('b18a3a', .8), M('6d6236', .8)
    rng = Random(12)
    for i in range(15):
        P(g, [(-120+17*i, -82, 1.3), (-120+17*i+rng.uniform(-4, 4), 82, 1.3)], .8 if i % 4 == 1 else .35, road if i % 4 == 1 else minor)
    for i in range(9):
        P(g, [(-124, -76+19*i, 1.35), (124, -76+19*i+rng.uniform(-5, 5), 1.35)], .8 if i % 3 == 1 else .35, road if i % 3 == 1 else minor)
    # Two avenues and the shore road cut across the grid.
    for line in ([(-120, -60), (-20, 0), (70, 30), (124, 74)], [(20, -82), (62, -30), (124, -8)],
                 [(124*u, 16*sin(4*u)-44) for u in (k/20-.0 for k in range(-20, 21))]):
        P(g, [(x, y, 1.4) for x, y in line], 1.1, road)
    for x in (-63, 0, 63):
        B(g, x, 0, 1.3, 1, 168, .3, '4d575f')


def dynamite(p):
    """A bound bundle of sticks, stood on end against the ice bucket."""
    g = put(p, 200, 134, .92, .3)
    g.rotation_euler.y = -.12
    paper, twine = M('6a2416', .6, grit=60), M('140e0c', .7)
    for i, (x, y) in enumerate(((-18, 0), (0, 0), (18, 0), (-9, -15), (9, -15), (-9, 15), (9, 15))):
        lift = (0, 5, 2, 8, 3, 0, 4)[i]
        C(g, x, y, lift, 9.2, 108, paper, 1, 28)
        C(g, x, y, lift+108, 7.6, 1.2, '3a1a10', .3, 24)
        for k in range(1, 7):
            ring(g, x, y, lift+15*k, 9.4, .45, '35100a')
    for z in (24, 78):
        for k in range(3):
            P(g, [(29*cos(a)*(1-.10*cos(6*a)), 27*sin(a)*(1-.10*cos(6*a)), z+3*k) for a in (tau*j/48 for j in range(48))], 1.9, twine, True)


def bucket(p):
    """A dented silver bucket, ice to the brim and a green bottle lying in it."""
    g = put(p, 134, 134, .95)
    g.rotation_euler.y = -.24
    silver = M('b9b6b4', .3, .8)
    lathe(g, 0, 0, 0, [(0, 0), (40, 0), (44, 3), (66, 92), (73, 97), (76, 101), (74, 104), (68, 101), (63, 92), (60, 84), (0, 82)], silver, 96)
    for z, r in ((8, 46), (84, 64.5)):
        ring(g, 0, 0, z, r, 1.4, M('8f8d8c', .3, .8))
    rng = Random(9)
    for _ in range(46):
        r, a = 56*rng.random()**.5, rng.random()*tau
        ice = B(g, r*cos(a), r*sin(a), 92+rng.random()*13, 19, 19, 17, M('cfd8dc', .14, .1), 4, rng.random()*2)
        ice.rotation_euler.x, ice.rotation_euler.y = rng.uniform(-.6, .6), rng.uniform(-.6, .6)
    bottle = G(g, 6, 14, 76, .5)
    bottle.rotation_euler.x = -.50
    green = M('0b2a14', .12, .1)
    lathe(bottle, 0, 0, 0, [(0, -6), (22, -4), (28, 2), (29, 70), (22, 92), (11, 108), (10, 140), (0, 142)], green, 48)
    lathe(bottle, 0, 0, 16, [(29.3, 0), (29.3, 34)], M('1c4a22', .6), 48)
    for z in (19, 47):
        ring(bottle, 0, 0, z, 29.4, .6, t.gold)


def dossiers(p):
    """An open register under the blinds: faces, names and figures nobody can read."""
    board = put(p, 143, 304, 1, -.55)
    B(board, 6, 8, 4, 274, 196, 8, '6e0f0d', 2)
    paper = grained('b39658', '94773f', 3, gloss=.85)
    for side in (-1, 1):
        B(board, side*64, 0, 10, 126, 182, 5, '8d7342', 1)
        B(board, side*64, 0, 13, 125, 180, .8, paper)
    B(board, 0, 0, 13.8, 7, 188, 1.4, '5c0f10', .5)
    rng = Random(77)
    ink = M('4a3a24', .9)
    for side in (-1, 1):
        for row in range(5):
            for col in range(2):
                x, y = side*64 - 49 + 63*col, -70 + 35*row
                if col and row % 2:
                    B(board, x+16, y, 14, 40, 22, .5, rng.choice(('8c3a22', '7f6a3c', '6b5a34')))
                    continue
                B(board, x, y, 14, 20, 25, .6, rng.choice(('4b3626', '2c2a2c', '5e5136')))
                head = C(board, x, y-2, 14.6, 5.6, .4, rng.choice(('8e6847', '7f5a3e', '98744f')), 0, 20)
                head.scale.y = 1.25
                B(board, x, y-8.5, 14.8, 11, 4, .4, '1a1512')
                B(board, x, y+10, 14.6, 17, 6, .4, rng.choice(('1d2530', '53211a', '2a2a22')))
                for k in range(4):
                    P(board, [(x+14, y-9+6*k, 14.2), (x+14+rng.uniform(10, 32), y-9+6*k, 14.2)], .55, ink if k else '6e2015')


def desk_lamp(p):
    """A long brushed foot, one thin stem and a tube of green glass, all on the slant."""
    metal = M('8c8478', .42, .5, grit=40)
    foot = put(p, 540, 86, .94, .86)
    for z, w, d in ((4, 136, 44), (11, 124, 32)):
        B(foot, 0, 0, z, w-d, d, 8, metal, 2)
        for x in (-(w-d)/2, (w-d)/2):
            C(foot, x, 0, z-4, d/2, 8, metal, 2)
    P(foot, [(4, 0, 12), (6, -16, 62), (4, -34, 104)], 3.6, metal)
    shade = put(p, 577, 34, .94, .86, 104)
    axis = G(shade, -96, 0, 0)
    axis.rotation_euler.y = pi/2
    glass = M('0f7a35', .16, .1, .35)
    lathe(axis, 0, 0, 0, [(0, 0), (14, 1), (18, 5), (18, 178), (14, 183), (0, 184)], glass, 48)
    P(shade, [(-84, 2, 18.4), (74, 2, 18.4)], 1.7, M('bfe8c4', .3, light=.6))
    P(shade, [(-100, -26, -8), (100, -26, -8)], 4.4, metal)


def stone_tray(p):
    """A pale stone ashtray with three rests and a smoked cigar."""
    g = put(p, 447, 212, 1)
    stone = M('b0aba0', .5, grit=34)
    lathe(g, 0, 0, 0, [(0, 0), (42, 0), (47, 4), (47, 20), (44, 23), (35, 23), (32, 20), (30, 9), (0, 8)], stone, 96)
    ash = grained('77726a', '2a2724', 9, gloss=.95, bump=.02, contrast=(.35, .6))
    C(g, 0, 0, 8, 30, 1.4, ash)
    for a in (-1.1, .75, 3.0):
        B(g, 39.5*cos(a), 39.5*sin(a), 21, 17, 9, 7, '6b665e', 2, a)
    axis = G(g, 12, 23, 26, 1.98)
    axis.rotation_euler.y = pi/2 + .10
    lathe(axis, 0, 0, 0, [(0, -36), (6, -35), (7.4, -28), (7.6, 20), (6, 30), (0, 31)], M('4a2114', .5, grit=60))
    C(axis, 0, 0, -39, 6.6, 6, M('6f6a63', grit=50), 1)


def satin(gun):
    """There is nothing in this dark room for polished steel to mirror: let it catch the blind like worn bluing."""
    for ob in gun.children_recursive:
        for mat in ob.data.materials if ob.type == 'MESH' else ():
            tree = mat.node_tree
            socket = tree.nodes['Principled BSDF'].inputs['Metallic']
            if socket.is_linked and socket.links[0].from_node.type != 'MATH':
                damp = tree.nodes.new('ShaderNodeMath')
                damp.operation, damp.inputs[1].default_value = 'MULTIPLY', .4
                tree.links.new(socket.links[0].from_socket, damp.inputs[0])
                tree.links.new(damp.outputs[0], socket)
            else:
                socket.default_value = min(socket.default_value, .4)


def den():
    from office import desk_clutter
    from office.render import sidearm
    s = stage((.018, .014, .017), -.62, VIEW)
    # Low sun through a blind: hard amber bars across the papers, running a little downhill.
    sun((.30, .62, -1), 9.5, (1, .60, .24), .022)
    # Measured from the middle of the desk. A shadow lands 90 to the right of its slat and 186 further off.
    for i in range(-6, 16):
        y = 364 - 54*i
        left, right = -1330, 890 if y > 160 else -170
        slat = B(None, (left+right)/2, y, 300, right-left, 30, 3, '2b1b14', 0, .10)
        slat.visible_camera = slat.visible_glossy = False
    # The slats stop short of the lamp's corner, which the sun never reaches.
    shutter = B(None, 245, -108, 299, 850, 540, 3, '2b1b14', 0, .10)
    shutter.visible_camera = shutter.visible_glossy = False
    # The green lamp's own pool on the wood, and a grey light from the room behind the bucket.
    kit.light((1.3, 2.7, 2.3), 430, (1, .76, .62), .4, (1.05, 1.4, 0), 1.7)
    area((2.6, 1.6, 3.2), (1.6, .6, 0), 74, (1, .80, .62), 1.4)
    area((-3.4, 2.6, 3), (-2, 1.4, .4), 26, (.80, .86, 1), 1.2)
    p = G(None, -320, -240)
    mahogany = grained('94381c', '3d0e07', 2.6, (.35, 7, 1), .40)
    B(p, 320, 140, -9, 1700, 1500, 18, mahogany, 0, -.04)
    street_map(p)
    bucket(p)
    dynamite(p)
    folder = put(p, 334, 386, 1, .05)
    B(folder, 0, 0, 2, 262, 212, 4, '6a100e', 2)
    leaf = put(p, 322, 374, 1, .04)
    B(leaf, 0, 0, 5.4, 236, 192, 1.5, grained('cf9f52', 'b98a42', 2.2, gloss=.85), .4)
    dossiers(p)
    rng = Random(3)
    for x, y in ((225, 228), (272, 218), (286, 233), (275, 245), (322, 238), (250, 264), (270, 268)):
        case = put(p, x, y, 1.05, rng.random()*tau)
        axis = G(case, z=3)
        axis.rotation_euler.y = pi/2
        lathe(axis, 0, 0, -6, [(0, 0), (2.6, 0), (2.6, 9), (1.5, 13), (0, 14)], t.bronze, 16)
    gun = sidearm(put(p, 240, 417, 1, 0, 8), 0, 0, -1.02, .78)
    satin(gun)
    # Two banded blocks by the portrait; the rest slid into a heap by the paper.
    for x, y, a, z in ((424, 122, -.22, 0), (415, 112, -.16, 16), (476, 354, .56, 0), (504, 352, .52, 16), (546, 392, .60, 0), (594, 412, .64, 0),
                       (586, 316, .98, 0)):
        notes(put(p, x, y, .70 if y < 200 else .78, a+(pi/2 if y > 330 else 0), z), x)
    stone_tray(p)
    paper = put(p, 590, 236, 1, pi+.12)
    paper.scale = (.98,)*3
    desk_clutter.newspaper(paper)
    t.telephone(put(p, 612, 164, .62, .42), 0, 0, 0)
    desk_lamp(p)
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
