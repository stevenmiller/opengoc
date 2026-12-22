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


def cot():
    # Enamel frame, brass knobs and sprung ticking.
    steel = material('30413f', .38, .51)
    for y in (-.91,1.43):
        for x in (-1.84,-.68):
            post((x,y,.57), .042, 1.14, steel)
            motor.prop_sphere((x,y,1.17),(.058,)*3,motor.brass)
            box((x,.26,.33),(.065,2.34,.13),steel,.01)
        for z in (.36, .94, 1.08):
            post((-1.26,y,z), .033, 1.16, steel, 'x')
        for i in range(9):
            post((-1.74+.12*i,y,.68),.017,.56,steel)
    box((-1.26,.26,.46),(1.14,2.25,.27),material('aa9380',grit=72),.09)
    for z in (.4,.54):
        pipe('d1be94',.009,(-1.78,-.87,z),(-.73,-.87,z),(-.69,-.83,z),(-.69,1.32,z))
    wool = material('6b776d',grit=38)
    box((-1.26,-.06,.60),(1.17,1.65,.13),wool,.06)
    box((-1.26,.68,.66),(1.14,.32,.11),material('cbbd9d',grit=48),.05)
    # A slumped edge with two woven stripes, pinned down by the top sheet.
    for j in range(32):
        verts = []
        for k in range(2):
            y = -.86+(j+k)*.049
            fold = .02*sin(y*29)+.035*sin(y*13)
            verts.extend([(-.68+fold,y,.19+.04*sin(y*6)),(-.66+fold,y,.42),
                          (-.65+fold*.55,y,.58),(-.71+fold*.3,y,.67),(-1.77,y,.67)])
        mesh = bpy.data.meshes.new('Woven stripe')
        mesh.from_pydata(verts, [], [(i,i+1,i+6,i+5) for i in range(4)])
        mesh.materials.append(ink('c8b99f') if j in (4,7,8) else wool)
        obj = bpy.data.objects.new('Blanket',mesh)
        bpy.context.collection.objects.link(obj)
    box((-1.26,1.08,.72),(.93,.48,.31),material('e0d3b7',grit=40),.15,-.05,.25)


def prison():
    rng = Random(45)
    camera((.73,-3.58,1.38),(-.03,.55,1.59),30)
    iron = material('31373e',.3,.65,grit=13)
    stone = material('80827f',grit=7)
    wood = material('80502d',grit=9)
    box((0,.31,-.13),(4.2,5,.24),material('555453',.32,.05,grit=12))
    for i in range(6):
        for j in range(7):
            box((-1.75+.7*i,-1.93+.7*j,-.044),(.696,.696,.09),material(rng.choice(['615e5b','666664','716959']),.35,grit=10),.005)
    for x in (-2.09,2.09):
        box((x,0,2.1),(.21,5.6,4.2),stone)
        box((x,0,.55),(.24,5.6,1.1),material('52645f',grit=10))
        box((x,0,1.11),(.28,5.6,.045),iron)
    box((0,0,3.97),(4.2,5.6,.22),stone)
    # Leave the window physically open. The blue shaft passes through its bars onto the floor.
    bricks = [material(c,grit=10) for c in ('857969','847e77','625e57','79776d','9b978e')]
    for row in range(20):
        for col in range(-1,11):
            x = -.2*(row%2)-1.8+col*.4
            if 8 <= row <= 15 and -.61 <= x <= .61:
                continue
            box((x,2.51,.1+.2*row),(.40,.34,.20),rng.choice(bricks),.007)
    for x in (-.65,.65):
        box((x,2.46,2.4),(.29,.49,1.6),stone,.01)
    for z in (1.6,3.19):
        box((0,2.42,z),(1.63,.58,.16),stone,.018)
    for x in (-.48,-.24,0,.24,.48):
        post((x,2.33,2.38),.03,1.58,iron)
    for z in (2.2,2.68):
        box((0,2.32,z),(1.16,.054,.08),iron)
    box((0,6,2.4),(6,.2,7),material('96caff',light=2.7))
    light((.54,4.68,4.14),2250,BLUE,.11,(-1.1,-.7,.1),1.24)
    light((0,2.07,2.32),145,BLUE,.6)
    cot()
    # A wall desk, stool, tin mug and letters in the warmer pool of light.
    for j in range(5):
        box((1.20,.51+j*.23,.88),(.93,.227,.076),wood,.014)
    for y in (.56,1.34):
        for x in (.82,1.58):
            box((x,y,.44),(.075,.075,.88),wood,.009)
        box((1.20,y,.79),(.8,.066,.15),wood,.01)
    for i in range(5):
        box((1.08,.78,.92+i*.005),(.27,.34,.005),'e7d4b2',turn=.31+i*.09)
    post((1.27,1.19,1.004),.084,.17,motor.ivory)
    post((1.27,1.19,1.09),.079,.012,motor.dark)
    pipe(motor.ivory,.013,(1.33,1.19,1.06),(1.39,1.19,1.06),(1.39,1.19,.97),(1.34,1.19,.96))
    post((1.14,-.06,.5),.31,.09,wood)
    for i in range(4):
        post((1.14+.21*cos(pi*.5*i),-.06+.21*sin(pi*.5*i),.23),.038,.46,wood)
    # Bent conduit and lamp shade.
    for x in (-1.84,-1.69):
        post((x,2.17,1.98),.056,3.96,iron)
        for z in (.23,1.37,2.98):
            post((x,2.17,z),.073,.084,motor.brass)
    pipe(iron,.025,(1.98,.98,2.26),(1.14,.98,2.26),(1.14,.98,2.07))
    bpy.ops.mesh.primitive_cone_add(vertices=48,radius1=.28,radius2=.08,depth=.22,location=(1.14,.98,2.04))
    bpy.context.object.data.materials.append(motor.cast_iron)
    motor.prop_sphere((1.14,.98,1.91),(.09,.09,.12),motor.lamp)
    light((1.14,.98,1.77),105,WARM,.14)
    light((.26,-1.61,2.71),115,BLUE,1.17)
    # Gate close to the camera with a heavy mortise lock.
    for x in (-.79,-.52,-.25,.02,1.14,1.41,1.68):
        post((x,-1.47,1.8),.042,3.61,iron)
    for x in (-.32,1.55):
        for z in (.48,2.27):
            box((x,-1.47,z),(.89,.11,.108),iron,.01)
    box((.02,-1.53,1.13),(.31,.12,.44),iron,.027)
    box((.02,-1.609,1.13),(.22,.048,.29),motor.brass,.012)
    post((.02,-1.64,1.16),.032,.025,motor.dark,'y')
    box((.02,-1.64,1.10),(.034,.025,.085),motor.dark)
    for x in (-.06,.10):
        for z in (1.02,1.24):
            post((x,-1.64,z),.012,.024,motor.chrome,'y')
    light((-.63,-2.38,2.47),78,WARM,.83)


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
