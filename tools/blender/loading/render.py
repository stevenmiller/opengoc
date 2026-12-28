# SPDX-License-Identifier: GPL-3.0-or-later
"""Two original sets, photographed at street level with the vehicle kit.

Blender -b --factory-startup -t 3 --python-exit-code 1 -P render.py -- OUT [Loading|Prison|order-21..order-24]
The objects of the four street order pointers (pointers.py) are lit in the same run.
Finish the plates with tools/ui_art/cursors.py, using the same output directory.
"""
from functools import lru_cache
from math import cos, pi, sin, tau
from pathlib import Path
from random import Random
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'vehicles'))
import render as motor
sys.path.insert(0, str(Path(__file__).resolve().parent))
import convict
import pointers


def linear(colour):
    return tuple((i/255)**2.2 for i in bytes.fromhex(colour))


@lru_cache(None)
def material(colour, gloss=.68, metal=0, light=0, grit=0):
    rgb = linear(colour)
    mat = motor.paint(colour, rgb, metal, gloss)
    tree = mat.node_tree
    shader = tree.nodes.get('Principled BSDF')
    if light:
        shader.inputs['Emission Color'].default_value = (*rgb, 1)
        shader.inputs['Emission Strength'].default_value = light
    if grit:
        coords = tree.nodes.new('ShaderNodeTexCoord')
        noise = tree.nodes.new('ShaderNodeTexNoise')
        noise.inputs['Scale'].default_value = grit
        noise.inputs['Detail'].default_value = 4
        bump = tree.nodes.new('ShaderNodeBump')
        bump.inputs['Strength'].default_value = .42
        bump.inputs['Distance'].default_value = .026
        tree.links.new(coords.outputs['Object'], noise.inputs['Vector'])
        tree.links.new(noise.outputs['Fac'], bump.inputs['Height'])
        tree.links.new(bump.outputs['Normal'], shader.inputs['Normal'])
    return mat


def ink(m):
    return material(m) if isinstance(m, str) else m


@lru_cache(None)
def cube(size, mat):
    x, y, z = (s/2 for s in size)
    mesh = bpy.data.meshes.new('Block')
    mesh.from_pydata([(a*x, b*y, c*z) for c in (-1, 1) for a, b in ((-1,-1),(1,-1),(1,1),(-1,1))], [],
                     [(3,2,1,0),(4,5,6,7),(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7)])
    mesh.materials.append(mat)
    return mesh


# Add masonry and paving *after* the cars. Otherwise every vehicle operation
# triggers a Blender dependency graph update for several thousand stones.
blocks = []


def box(pos, size, mat, bevel=0, turn=0, tilt=0):
    blocks.append((pos, size, mat, bevel, turn, tilt))


def place_block(pos, size, mat, bevel, turn, tilt):
    obj = bpy.data.objects.new('Block', cube(size, ink(mat)))
    bpy.context.collection.objects.link(obj)
    obj.location = pos
    obj.rotation_euler.z = turn
    obj.rotation_euler.x = tilt
    if bevel:
        edge = obj.modifiers.new('Roundover', 'BEVEL')
        edge.width, edge.segments, edge.harden_normals = bevel, 3, True
    return obj


def post(pos, r, length, mat, axis='z'):
    motor.disc(pos, r, length, ink(mat), axis)


def pipe(mat, r, *pts):
    motor.piping(pts, r, ink(mat))


def light(pos, power, colour, radius, aim=None, angle=1.2):
    data = bpy.data.lights.new('Source', 'SPOT' if aim else 'POINT')
    data.color, data.energy, data.shadow_soft_size = colour, power, radius
    obj = bpy.data.objects.new('Source', data)
    bpy.context.collection.objects.link(obj)
    obj.location = pos
    if aim:
        obj.rotation_euler = (Vector(aim)-Vector(pos)).to_track_quat('-Z', 'Y').to_euler()
        data.spot_size, data.spot_blend = angle, .65
    return obj


def camera(pos, aim, lens):
    bpy.ops.object.camera_add(location=pos)
    cam = bpy.context.object
    bpy.context.scene.camera = cam
    cam.rotation_euler = (Vector(aim)-Vector(pos)).to_track_quat('-Z', 'Y').to_euler()
    cam.data.lens = lens


def parent(name, pos=(0,0,0), angle=0):
    obj = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(obj)
    obj.location, obj.rotation_euler.z = pos, angle
    motor.chassis = obj


def rig():
    cube.cache_clear()
    material.cache_clear()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Dusk')
    scene.world.color = (.19,.29,.49)
    scene.render.engine = 'CYCLES'
    scene.cycles.device = 'CPU'
    scene.cycles.seed = 1928
    scene.cycles.samples = 12
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 4
    scene.render.image_settings.file_format = 'PNG'
    scene.render.resolution_x, scene.render.resolution_y = 1280, 960
    scene.render.resolution_percentage = 100
    scene.render.dither_intensity = 0
    scene.view_settings.view_transform = 'AgX'
    scene.view_settings.look = 'AgX - Medium High Contrast'
    set_finishes()
    parent('Set')
    return scene


def set_finishes():
    """The metals and glass of the buildings, lamp posts and cell."""
    for name, mat in {
        'dark': material('17212a', .2, .33), 'rubber': material('181821'),
        'glass': material('263d4f', .09, .66), 'chrome': material('dae0e6', .18, .91),
        'brass': material('e6ac50', .29, .65), 'ivory': material('e2d3ad'),
        'red': material('e43017', light=2), 'lamp': material('ffe1ac', light=15),
        'cast_iron': material('263734', .38, .6), 'prop_brass': material('bc9148', .37, .62),
        'prop_glass': material('ffdb96', light=11),
    }.items():
        setattr(motor, name, mat)


WARM = (1,.52,.2)
BLUE = (.35,.58,1)


def brickwork(rng, centre, y, length, high, colours):
    box((centre, y+.15, high/2), (length,.27,high), material('81776a', grit=13))
    bricks = [material(c, grit=16) for c in colours]
    for j in range(round(high/.14)):
        for i in range(round(length/.32)):
            x = centre-length/2+.16+i*.32+.16*(j%2)
            box((x, y+.04, j*.14+.07), (.31,.10,.13), rng.choice(bricks), .005)


def windows(x, y, bottom, width, height, glass, divider):
    frame = material('293335', .33)
    box((x,y,bottom+height/2), (width,.19,height), frame, .025)
    box((x,y-.1,bottom+height/2), (width-.12,.04,height-.09), glass)
    for dx in (-.49*width,.49*width):
        box((x+dx,y-.14,bottom+height/2), (.09,.12,height), frame, .01)
    for k in range(1, divider):
        box((x-width/2+k*width/divider,y-.14,bottom+height/2), (.04,.07,height), frame)
    for z in (0, height*.71, height):
        box((x,y-.16,bottom+z), (width+.05,.09,.057), frame, .01)
    box((x,y-.15,bottom-.08), (width+.29,.34,.14), 'aa9a83', .02)


def hotel(rng):
    brickwork(rng, 1, 3.9, 12, 7.7, ['833d2c','9e5742','64382f','964a32','7f4136'])
    box((1,4.1,10), (12,.6,6), '8b5947')
    for z, depth, h in ((.27,.38,.34),(3.52,.48,.16),(3.68,.32,.15),(7.3,.44,.27),(11.3,.48,.17)):
        box((1,3.74,z), (12.3,depth,h), 'c1b6a4', .026)
    for x in (-4.85,-1.9,1.8,5.3):
        box((x,3.68,1.91), (.37,.54,3.24), '37403b', .025)
        for z in (.51,3.2):
            box((x,3.67,z), (.56,.6,.39), '928777', .02)
    for x in (-3.39,3.55,6.34):
        windows(x, 3.73, .69, 2.35, 2.28, material('ffd396', light=2.4), 5)
        for j in range(12):
            box((x,3.53,2.92-j*.043), (2.26,.07,.023), '704b2e')
        for k in range(9):
            height = rng.uniform(.19,.37)
            for z, r, h in ((.7+height/2,.068,height),(.74+height,.026,.11)):
                post((x-1+k*.24,3.52,z), r, h, rng.choice(['315046','6c3520','844d23']))
        light((x,3.25,1.8), 130, WARM, .7)
    for x in (-.67,.57):
        box((x,3.72,1.55), (1.21,.28,2.82), '442b21', .025)
        windows(x, 3.55, 1.16, .91, 1.61, material('ed9958', light=1), 2)
        box((x,3.56,.72), (.86,.08,.58), '714328', .04)
        post((x*.43,3.4,1.22), .047, .37, motor.brass)
    for k in range(3):
        box((0,3.33+.17*k,.18+.07*k), (3.17-.18*k,1.03,.16), '877766', .025)
    for floor in range(3):
        for i in range(6):
            x = -4+2*i
            windows(x,3.72,4.22+3.55*floor,1.21,2.21,
                    rng.choice([motor.glass,material('ffdb9b',light=1.65)]),2)
    # Fan of bulbs and a cantilevered marquee over the brass doors.
    for z, width, mat in ((3.06,3.5,motor.brass),(3.24,3.62,motor.cast_iron),(3.42,3.7,motor.brass)):
        box((0,2.62,z), (width,2.35,.14), mat, .045)
    for k in range(17):
        post((-1.6+k*.2,1.42,3.24), .048,.10, motor.lamp,'y')
    for x in (-1.74,1.74):
        for j in range(10):
            post((x,1.58+j*.19,3.24),.048,.19,motor.lamp,'x')
        pipe(motor.cast_iron,.035,(x,1.65,3.45),(x*.86,3.72,5.4))
    light((0,2.55,2.95),265,WARM,.75)
    light((0,1.44,4.38),180,WARM,.8)


def skyline(rng):
    for n in range(17):
        x, y = -18-rng.random()*7, -26+3.7*n
        height = rng.uniform(8,26)
        body = material(rng.choice(['394351','515966','414652']), light=.23)
        for i in range(3):
            box((x,y,height/2+i*1.45), (4-i,3.6-i*.85,height), body)
        post((x,y,height+3.5),.055,3,motor.dark)
        for i in range(5):
            for j in range(int(height/1.4)):
                if rng.random()<.53:
                    box((x+2,y-1.28+i*.64,.9+1.37*j), (.02,.32,.68), material('ffdab0',light=rng.choice([1,2,4])))


def saloons(*cars):
    """The street sprites' own saloon, in the kit's finishes with the lamps switched on."""
    motor.motor_paints()
    motor.lamp, motor.red = material('ffe1ac', light=15), material('e43017', light=2)
    for x, y, angle, colour in cars:
        parent('Saloon', (x,y,0), angle)
        # Gloss and metal as in the street studio, so the coachwork reflects alike.
        motor.build('sedan', motor.paint(colour, linear(colour), .18, .26))
    set_finishes()
    parent('Set')


def clear_windows():
    """Keep the bare fill lights out of the raked car windows; they show the lit street instead."""
    panes = bpy.data.collections.new('Car windows')
    for obj in bpy.data.objects:
        if obj.name.startswith('Glazing'):
            panes.objects.link(obj)
    for link in panes.collection_objects:
        link.light_linking.link_state = 'EXCLUDE'
    for obj in bpy.data.objects:
        if obj.type == 'LIGHT':
            obj.light_linking.receiver_collection = panes


def street():
    rng = Random(31)
    camera((6,-7.2,1.28),(-1.15,.1,2.04),30)
    # Broad specular patches of rainwater between the worn stone setts.
    box((-4,-2,-.083),(32,13,.14),material('515966',.12,.44,grit=2))
    stones = [material(c,.22,.24,grit=9) for c in ('575656','4f5053','73706a','495059','71655f')]
    for j in range(43):
        for i in range(51):
            x,y = -10+i*.34+.17*(j%2),1.12-.19*j
            if x+y < -9:
                continue
            box((x,y,-.067+rng.uniform(-.018,.013)), (.332,.183,.14), rng.choice(stones), .021)
    for i in range(27):
        for y in (2.55,-7.23):
            box((-18+i,y,.055),(.995,2.72,.18),material('726f6a',.26,.11,grit=8),.017)
    hotel(rng)
    skyline(rng)
    for i in range(4):
        for side in (-1,1):
            x = -7.15-i*4.15
            y = 4 if side>0 else -8.6
            box((x,y+side*1.5,5.5), (4.15,3,11), rng.choice(['605851','794a38','9c826b']))
            for j in range(3):
                for dx in (-.92,.92):
                    windows(x+dx,y,1+j*3,1.35,1.79,material('ffc484',light=rng.choice([.04,.8,1.9])),2)
            if side > 0:
                for z in (.44, 3.19, 9.72):
                    box((x,3.88,z),(4.15,.41,.18),'9e907c',.018)
                for dx in (-1.95,1.95):
                    box((x+dx,3.91,5.4),(.19,.22,10.8),'5c5050',.015)
    for x,y in [(3.45,1.55),(-5.7,1.55),(-11.3,-5.95)]:
        parent('Corner post',(x,y,.14))
        motor.post(False)
        light((x,y-.37,3.64),410,WARM,.42)
    saloons((0,-.55,-.24,'294553'), (-7.3,-.3,0,'7a2a23'), (-11.4,-4.7,pi,'79684f'))
    for side in (-1,1):
        y = -.55+side*.63-.51
        light((2.29,y,1.01),125,(1,.74,.4),.15,(5,y-.5,0),.93)
    light((.15,-4.3,5),1150,BLUE,2.7)
    light((4,-2.5,2.8),360,(1,.78,.57),1.5)
    light((-5.5,1.6,3.2),750,WARM,1.4)
    light((-12,-3,5),1200,BLUE,1.8)
    clear_windows()


def bedstead(side):
    """Two bunks of painted tube against a side wall. The near end leaves the picture; the far end is bent over."""
    tube = material('46564c', .42, .25)
    ticking, grey = convict.cloth('2f3426', worn=.7), convict.cloth('8f8a80', worn=.65)
    inner = .46*side if side < 0 else .52
    outer, near, far = inner + 1.26*side, -1.40, .50

    def bend(y, z, corner=.13):
        """The rounded end of a bedstead, from the inner post up and over to the wall."""
        arc = [(inner + side*corner*(1-cos(a)), y, z - corner*(1-sin(a))) for a in (pi/2*k/8 for k in range(9))]
        pipe(tube, .019, *arc, (outer, y, z))

    for y, top in ((near, 2.6), (far, 1.71)):
        pipe(tube, .023, (inner, y, 0), (inner, y, top))
        pipe(tube, .023, (outer, y, 0), (outer, y, top))
        for z in (.31, 1.43):
            post((inner, y, z), .031, .10, tube)
    bend(far, 1.84)
    bend(far, .74)
    bend(near, .665)
    for y in (near, far):
        for z in (.45, 1.42):
            pipe(tube, .019, (inner, y, z), (outer, y, z))
    pipe(tube, .021, (inner, near, 1.605), (outer, near, 1.605))
    for z in (.31, 1.43):
        # Angle iron along the bed, with the springs hooked into it.
        box((inner, (near+far)/2, z), (.012, far-near, .062), tube, .004)
        box((inner+side*.02, (near+far)/2, z-.028), (.045, far-near, .008), tube)
        for k in range(17):
            y = near + .07 + k*.11
            sag = .10 + .012*sin(k*2.1)
            pipe(material('a5713f', .4, .5), .0045, *((inner + (outer-inner)*t, y, z - 4*sag*t*(1-t)) for t in (j/10 for j in range(11))))
        # The mattress sags with them.
        rows = []
        for j in range(41):
            y = near + .03 + (far-near-.06)*j/40
            row = []
            for i in range(61):
                a = pi*(i/60)*2 - pi/2
                u, v = max(-1, min(1, 1.35*sin(a))), max(-1, min(1, 1.5*cos(a)))
                across = .5 - .485*u
                dip = -.09*(1-(2*across-1)**2) if z > 1 else -.02
                lump = .012*convict.fold(5*across, 4*y, z+v)
                row.append((inner + (outer-inner)*across, y, z + .095 + dip + (.075+lump)*v))
            rows.append(row)
        convict.sheet(rows, ticking, True)
    # A plain end to the top mattress, seen square on.
    box((inner+side*.63, near+.05, 1.525), (1.20, .03, .14), ticking, .02)

    # Below: a rumpled sheet, thrown back from a brown blanket.
    def spread(y0, y1, lift, mat, seed, over=.02):
        rows = []
        for j in range(61):
            y = y0 + (y1-y0)*j/60
            row = []
            for i in range(71):
                t = i/70
                x = inner + side*(1.24*max(0, t-.10)/.9)
                drop = max(0, .10-t)/.10
                z = .31 + .172 + lift - .13*drop - over*(1-(1-drop)**2)
                z += (1-.6*drop)*(.022*convict.fold(4*x, 3.2*y, seed) + .013*convict.fold(9*x+2*y, 6*y, seed+3) + .006*convict.fold(20*x+9*y, 11*y, seed))
                row.append((x - side*(.012*drop + .010*drop*convict.fold(seed, 9*y, 1)), y, z))
            rows.append(row)
        convict.sheet(rows, mat)
    spread(near+.06, far-.03, .012, grey if side > 0 else convict.cloth('b9b0a0', worn=.7), 2.5*side)
    if side < 0:
        spread(near+.02, -.55, .052, convict.cloth('6b4630', worn=.6), 8)
    # Above: a blanket spills over the inner rail, piled higher towards the pillow.
    rows = []
    for j in range(81):
        t = j/80
        y = near + .05 + (far-near-.09)*t
        top = 1.61 + .20*t**1.3
        hem = 1.475 + .030*convict.fold(4*y, side, 2)
        row = []
        for i in range(41):
            u = i/40
            if u < .45:
                x, z = .34*(1-u/.45), top + .03*convict.fold(6*y, 9*u, side)
            else:
                w = (u-.45)/.55
                x, z = -.030*sin(pi*w)**.7 - .012, top + (hem-top)*w**1.15
            wave = .009*sin(13*y+3*u+side)*max(0, u-.3) + .026*convict.fold(3.6*y, 2*u, 4+side)
            row.append((inner + side*(x - wave - .012), y, z))
        rows.append(row)
    convict.sheet(rows, convict.cloth('b3a586', worn=.72))


def scratches():
    """Days counted on the plaster, and the cracks around them."""
    dark = material('17130f', .1)
    rng = Random(8)
    for x, z, marks, crossed in ((-1.50, .885, 4, True), (-1.20, .985, 3, False), (-1.53, .695, 4, True), (-1.25, .675, 4, True)):
        for k in range(marks):
            u = x + .043*k
            pipe(dark, .0045, (u+rng.uniform(-.004, .02), 1.246, z+.055), (u+rng.uniform(-.02, .004), 1.246, z-.055))
        if crossed:
            pipe(dark, .0045, (x-.05, 1.244, z-.012), (x+.20, 1.244, z+.018))
    for x, z, turn, n in ((.40, 2.02, -1.15, 16), (.95, .75, -.75, 9), (-.62, 1.30, -1.8, 7)):
        line = [(x, 1.247, z)]
        for _ in range(n):
            turn += rng.uniform(-.5, .5)
            turn = max(-2.2, min(-.6, turn))
            x, z = x + .055*cos(turn), z + .055*sin(turn)
            line.append((x, 1.247, z))
        pipe(dark, .0028, *line)


def prison():
    """A convict between two double bunks, met by one warm lamp from the door."""
    rng = Random(45)
    camera((0, -3.4, .885), (0, 0, .885), 39.8)
    # Look level and shift the plate instead of tilting it: every bedpost stays upright.
    bpy.context.scene.camera.data.shift_y = .056
    bpy.context.scene.world.color = (.010, .012, .016)
    bpy.context.scene.cycles.samples = 48
    bpy.context.scene.view_settings.exposure = -.42
    iron = material('2b3034', .35, .6, grit=13)
    # Concrete floor, whitewashed boards of brick behind, bare red brick down the sides.
    box((0, -.6, -.06), (4.2, 4.6, .12), material('574d45', .9, grit=9))
    lime = [material(c, grit=22) for c in ('85817b', '827e78', '88847e', '807c76')]
    for row in range(68):
        z = .02 + .04*row
        x = -1.95 - .12*(row % 2)
        while x < 1.95:
            left, right = x, x + .24
            if z > 1.84:     # cut the courses to the window
                if left < -.35 < right:
                    right = -.35
                elif left < .35 < right:
                    left = .35
            if z < 1.84 or right <= -.35 or left >= .35:
                box(((left+right)/2, 1.30, z), (right-left-.0008, .10, .0388), lime[int(convict.fold(2*x, 0, 2*z)*4+rng.random()*2) % 4], .002)
            x += .24
    for x in (-1.155, 1.155):
        box((x, 1.38, 1.6), (1.61, .06, 3.2), material('77706a'))
    box((0, 1.38, .92), (.72, .06, 1.84), material('77706a'))
    box((0, 1.235, .05), (3.9, .03, .11), material('4a3c33', .2), .006)
    red = [material(c, grit=12) for c in ('5b2e20', '66372a', '4f281d', '613224')]
    for side in (-1, 1):
        box((side*1.95, -.5, 1.5), (.10, 4.4, 3.2), '2e2019')
        for row in range(34):
            for col in range(14):
                box((side*1.88, -1.75+.235*col+.117*(row % 2), .045+.083*row), (.06, .226, .074), rng.choice(red), .004)
    # A drain pipe in the right corner.
    post((1.32, 1.17, 1.5), .045, 3, material('5e3d26', .2, .1))
    # The window: a deep, dark opening with five bars and only roofs beyond it.
    box((0, 1.21, 1.79), (.77, .13, .125), material('857a70', grit=14), .008)
    for x in (-.38, .38):
        box((x, 1.42, 2.4), (.06, .34, 1.2), material('46403b'))
    for k in range(5):
        post((-.24+.12*k, 1.32, 2.4), .0135, 1.3, material('8a8078', .4, .5))
    box((0, 2.4, 2.6), (3, .02, 2.2), material('0f2024', light=.10))
    for x, w, h in ((-.36, .30, 2.36), (-.05, .24, 2.22), (.22, .22, 2.42), (.46, .2, 2.28)):
        box((x, 2.2, h/2), (w, .05, h), '050607')
    scratches()
    # A torn picture postcard, pinned up askew: a long road and a car on it.
    card = (1.10, 1.245, 1.205)
    for dx, dz, w, h, colour in ((0, 0, .27, .20, '8d8271'), (.004, .004, .235, .165, '1f1b1a'), (-.03, .035, .15, .055, '4c4641'), (.03, -.03, .13, .034, '6d6458'),
                                 (.035, -.004, .06, .026, '6d6458')):
        box((card[0]+dx, card[1]-.004*(1+len(colour) % 3), card[2]+dz), (w, .003, h), colour)
    # A strip of blue enamel against the wall and the ball at the end of its chain.
    box((-.055, .62, .17), (.10, .035, .34), material('7f9aa6', .5, .1), .008, .2, -.10)
    motor.prop_sphere((.375, -.02, .132), (.132,)*3, material('2c2c30', .45, .4, grit=16))
    for k in range(9):
        t = k/8
        bpy.ops.mesh.primitive_torus_add(major_radius=.013, minor_radius=.0035, major_segments=20, minor_segments=8,
                                         location=(.205+.11*t, -.03-.09*sin(pi*t), .045-.03*sin(pi*t)), rotation=(pi/2*(k % 2), .5, .4))
        bpy.context.object.data.materials.append(iron)
    for side in (-1, 1):
        bedstead(side)
    parent('Set')
    convict.stand()
    # One lamp over the door does the work; its edge falls across the wall and the bunks.
    light((-.12, -3.3, 1.9), 350, (1, .90, .74), .09, (0, .3, .90), .70)
    # Light thrown back from the floor under his chin, and the cold of the corridor on the tubes.
    light((-.10, -1.5, .80), 3, (1, .78, .48), .05, (0, 0, 1.60), .20)
    light((-1.0, -2.9, 2.5), 14, (.70, .86, .80), .5, (-.7, -.6, .9), 1.5)
    light((-.30, -1.9, 1.30), 16, (1, .84, .66), .12, (-1.0, .1, .42), .75)
    light((1.2, -2.9, 2.6), 9, (.72, .80, .95), .5, (.8, -.4, 1), 1.5)
    # A little brown dusk under each upper bunk: springs, bare brick and the counted days.
    for side in (-1, 1):
        light((side*.95, -.75, .62), 2.6, (1, .70, .46), .35)
        light((side*.85, .85, 1.25), 1.6, (1, .74, .52), .3)


def main():
    out, *only = sys.argv[sys.argv.index('--')+1:]
    root = Path(out)
    root.mkdir(parents=True, exist_ok=True)
    for name, build in [('Loading', street), ('Prison', prison)]:
        if only and name not in only:
            continue
        scene = rig()
        build()
        for args in blocks:
            place_block(*args)
        blocks.clear()
        path = root / f'{name}.png'
        scene.render.filepath = str(path.resolve())
        bpy.ops.render.render(write_still=True)
        motor.remove_stamps(path)
    for number in pointers.SUBJECTS:
        if not only or f'order-{number}' in only:
            motor.remove_stamps(pointers.render(root, number))


if __name__ == '__main__':
    main()
