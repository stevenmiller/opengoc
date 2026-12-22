# SPDX-License-Identifier: GPL-3.0-or-later
"""The eleven attribute keys: small lit scenes, cropped by the frame on every side.

Each key tells its rating as a moment in the trade, in the order of skill_bars
(organiser.rs). Work on a forty-unit square: x runs right, z runs up from the
bottom edge and the lens looks along +y. The printed keys are 36 and 28 pixels
wide, so nothing that matters is thinner than two units.
"""
from contextlib import contextmanager
from math import atan2, cos, exp, pi, sin, sqrt, tau

import bpy
from mathutils import Matrix, Vector, noise

from controls import INK, RED, WINE
from portraits import render as portrait
from portraits.classic import Features, sitting
from reliefs import block, line, oval, slab

SKIN, TAN, GUN = 'e2a47a', 'c98d62', '4c5762'


# Staging -----------------------------------------------------------------

@contextmanager
def lighting(scene):
    """One bounce fills the shadows. Leave the shared studio as it was."""
    cycles = scene.cycles
    before = cycles.max_bounces, cycles.samples
    cycles.max_bounces, cycles.samples = 2, 96
    lamps = [(o, o.data.energy, o.data.angle, o.data.color[:], o.rotation_euler.copy())
             for o in scene.objects if o.type == 'LIGHT']

    def reset():
        for lamp, energy, angle, colour, aim in lamps:
            lamp.data.energy, lamp.data.angle, lamp.data.color = energy, angle, colour
            lamp.rotation_euler = aim
    try:
        yield reset
    finally:
        reset()
        cycles.max_bounces, cycles.samples = before


def suns(*settings):
    """Key, fill, foot and rim, in the order of studio.init."""
    lamps = [o for o in bpy.context.scene.objects if o.type == 'LIGHT' and o.data.type == 'SUN']
    for lamp, (energy, colour) in zip(lamps, settings):
        lamp.data.energy = energy
        lamp.data.color = tint(colour)[:3]
    return lamps


def lamp(x, y, z, colour, power, size=1.5):
    data = bpy.data.lights.new('Practical', 'POINT')
    data.energy, data.shadow_soft_size = power, size
    data.color = tint(colour)[:3]
    obj = bpy.data.objects.new('Practical', data)
    bpy.context.scene.collection.objects.link(obj)
    obj.location = x, y, z-40
    return obj


def tint(code):
    return tuple((v/255)**2.2 for v in bytes.fromhex(code)) + (1,)


def mix(a, b, t):
    t = max(0, min(1, t))
    return tuple(u+(v-u)*t for u, v in zip(a, b))


def unlit(name):
    """Print the colour attribute without any light: skies, glows and sparks."""
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()
    ink = tree.nodes.new('ShaderNodeVertexColor')
    ink.layer_name = 'Ink'
    glow = tree.nodes.new('ShaderNodeEmission')
    out = tree.nodes.new('ShaderNodeOutputMaterial')
    tree.links.new(ink.outputs['Color'], glow.inputs['Color'])
    tree.links.new(glow.outputs[0], out.inputs['Surface'])
    return material


def backdrop(wash, depth=60, n=80):
    """Paint a sheet from a function of x and height, both 0 to 40."""
    points = [(-2+44*i/n, -2+44*j/n) for j in range(n+1) for i in range(n+1)]
    mesh = bpy.data.meshes.new('Backdrop')
    mesh.from_pydata([(x, depth, z-40) for x, z in points], [],
                     [(j*(n+1)+i, j*(n+1)+i+1, (j+1)*(n+1)+i+1, (j+1)*(n+1)+i)
                      for j in range(n) for i in range(n)])
    ink = mesh.color_attributes.new('Ink', 'FLOAT_COLOR', 'POINT')
    for spot, (x, z) in zip(ink.data, points):
        spot.color = tuple((max(0, v)/255)**2.2 for v in wash(x, z)) + (1,)
    mesh.materials.append(unlit('Wash'))
    obj = bpy.data.objects.new('Backdrop', mesh)
    bpy.context.scene.collection.objects.link(obj)
    # The wash is a printed ground, not a lamp behind the sitters.
    obj.visible_diffuse = obj.visible_glossy = obj.visible_shadow = False
    return obj


def flare(x, z, depth, points, bands, turn=0):
    """A flat, unlit star. Bands of (scale, colour) run from the rim inwards."""
    for k, (scale, colour) in enumerate(bands):
        mesh = bpy.data.meshes.new('Flare')
        n = len(points)
        rim = [(x+scale*r*cos(turn+i*tau/n), depth-.1*k, z-40+scale*r*sin(turn+i*tau/n))
               for i, r in enumerate(points)]
        mesh.from_pydata([(x, depth-.1*k, z-40), *rim], [], [(0, i+1, (i+1) % n+1) for i in range(n)])
        ink = mesh.color_attributes.new('Ink', 'FLOAT_COLOR', 'POINT')
        for spot in ink.data:
            spot.color = tint(colour)
        mesh.materials.append(unlit('Spark'))
        obj = bpy.data.objects.new('Flare', mesh)
        bpy.context.scene.collection.objects.link(obj)
        obj.visible_shadow = obj.visible_diffuse = obj.visible_glossy = False


@contextmanager
def posed(x, z, *, y=0, turn=0, tip=0, lean=0, scale=1):
    """Gather the props built inside and pose them together.

    turn swings about the upright, tip shows the top, lean is clockwise."""
    before = set(bpy.context.scene.objects)
    stand = bpy.data.objects.new('Stand', None)
    bpy.context.scene.collection.objects.link(stand)
    yield stand
    for obj in set(bpy.context.scene.objects)-before-{stand}:
        if obj.parent is None:
            obj.parent = stand
    stand.matrix_world = (Matrix.Translation((x, y, z-40)) @ Matrix.Rotation(lean, 4, 'Y')
                          @ Matrix.Rotation(tip, 4, 'X') @ Matrix.Rotation(turn, 4, 'Z')
                          @ Matrix.Scale(scale, 4))


def polish(obj, rough=.28, metal=.0, shine=.6):
    """A private copy of the finish: enamel, nickel or glass."""
    for slot in obj.material_slots:
        slot.material = slot.material.copy()
        shader = slot.material.node_tree.nodes['Principled BSDF']
        shader.inputs['Roughness'].default_value = rough
        shader.inputs['Metallic'].default_value = metal
        shader.inputs['Specular IOR Level'].default_value = shine
    return obj


class Cloth(portrait.Model):
    """Closed limbs, welded into one skin so hands and sleeves have no seams."""
    def limb(self, colour, points, radius, flat=1):
        """A tapered tube with round ends. flat squeezes it from front to back."""
        points = [Vector(p) for p in points]
        radius = radius if isinstance(radius, (list, tuple)) else [radius]*len(points)
        path, girth = [], []
        for i in range(len(points)-1):
            p = [points[max(0, min(len(points)-1, i+k))] for k in (-1, 0, 1, 2)]
            for j in range(6):
                t = j/6
                path.append(p[1] + .5*t*((p[2]-p[0]) + t*((2*p[0]-5*p[1]+4*p[2]-p[3])
                                                         + t*(3*(p[1]-p[2])+p[3]-p[0]))))
                girth.append(radius[i]+t*(radius[i+1]-radius[i]))
        path.append(points[-1])
        girth.append(radius[-1])
        first, last = (path[0]-path[1]).normalized(), (path[-1]-path[-2]).normalized()
        cap = [(sin(a), cos(a)) for a in (.02, .4, .8, 1.2)]
        r0, r1 = girth[0], girth[-1]
        path = ([path[0]+first*r0*c for s, c in cap] + path
                + [path[-1]+last*r1*c for s, c in reversed(cap)])
        girth = [r0*s for s, c in cap] + girth + [r1*s for s, c in reversed(cap)]
        rows, side = [], None
        for i, (spot, r) in enumerate(zip(path, girth)):
            along = (path[min(i+1, len(path)-1)]-path[max(0, i-1)]).normalized()
            if side is None:
                side = along.cross(Vector((0, 1, 0)) if abs(along.y) < .9 else Vector((1, 0, 0)))
            side = (side-along*side.dot(along)).normalized()
            up = along.cross(side)
            ring = []
            for k in range(14):
                off = r*(side*cos(k*tau/14)+up*sin(k*tau/14))
                off.y *= flat
                ring.append(tuple(spot+off))
            rows.append(ring)
        self.patch(rows, colour, True)

    def weld(self, grain=.32, settle=6):
        obj = self.place(0)
        fuse = obj.modifiers.new('Weld', 'REMESH')
        fuse.mode, fuse.voxel_size, fuse.use_smooth_shade = 'VOXEL', grain, True
        ease = obj.modifiers.new('Settle', 'SMOOTH')
        ease.factor, ease.iterations = .5, settle
        return obj


def person(x, z, scale, number, take=0, *, suit=0, hat=None, tie=None, turn=0, tip=0, lean=0,
           y=0, dye=None, look=Features()):
    """A bust from the card portraits, coat and hat included. z is the coat hem."""
    m = portrait.Model()
    sitting(m, number, take, look)
    portrait.wardrobe.jacket(m, suit)
    portrait.wardrobe.tie(m, suit if tie is None else tie)
    if hat is not None:
        portrait.wardrobe.hat(m, hat)
    obj = m.place(0)
    for slot, colour in enumerate(m.materials):
        if dye and colour in dye:
            obj.data.materials[slot] = portrait.paint(dye[colour])
    obj.matrix_world = (Matrix.Translation((x, y, z-40)) @ Matrix.Rotation(lean, 4, 'Y')
                        @ Matrix.Rotation(tip, 4, 'X') @ Matrix.Rotation(turn, 4, 'Z')
                        @ Matrix.Scale(scale, 4))
    return obj


def grip(skin, thumb=1, spread=2.45):
    """A hand closed round a bar on the x axis, seen from the finger side.

    The knuckles are uppermost and the wrist leaves behind them. thumb is the
    end of the bar on which the thumb lies."""
    m = Cloth()
    for i in range(4):
        x = (i-1.5)*spread*-thumb
        length = (.92, 1.05, 1, .84)[i]
        m.limb(skin, [(x, 1.4, 3.6), (x, -1.9, 3.4*length), (x, -3.2, .8), (x, -2.4, -2*length), (x*.96, -.1, -2.4)],
               [1.5, 1.45, 1.32, 1.22, 1.05])
    m.limb(skin, [(-3.3, 3, 4), (3.3, 3, 4)], 2.5)
    m.limb(skin, [(-2.6, 4.2, 6.6), (2.6, 4.2, 6.6)], 2.7)
    m.limb(skin, [(3.6*thumb, 3, 4), (5.4*thumb, .4, 1.5), (4.2*thumb, -2.7, -1.6), (1.6*thumb, -4, -2.3)],
           [2, 1.7, 1.45, 1.2])
    return m


# The keys ----------------------------------------------------------------

def mind(b, p):
    """Intelligence: a lit-up brain."""
    def wash(x, z):
        r = sqrt(((x-20)/1.22)**2+((z-21.5)/.98)**2)
        r += .35*sin(11*atan2(z-21, x-20))
        if r < 16:
            return mix((255, 252, 200), (252, 224, 58), (r-12)/4)
        return mix((246, 222, 52), (32, 178, 50), (r-16)/4.2)
    backdrop(wash)
    grey, dark = 'd3c8bd', 'a3968c'

    def lobe(centre, size, freq, seed, colour, crease=1.0, squash=None):
        m = portrait.Model()
        rows = []
        for j in range(121):
            t = pi*(j/120-.5)
            row = []
            for i in range(240):
                a = i*tau/240
                n = Vector((cos(t)*cos(a), cos(t)*sin(a), sin(t)))
                # Grooves follow the zero lines of a warped field: long
                # winding folds of even width, like a walnut.
                q = Vector((n.x*size[0], n.y*size[1], n.z*size[2]))*freq
                # Three samples: noise_vector gives a different field in every run.
                q += 1.25*Vector([noise.noise(q*.7+Vector((seed+17*k, 2, 5))) for k in range(3)])
                v = noise.noise(q+Vector((seed*3.1, seed, 0)))
                fold = exp(-(v/.10)**2)
                r = 1 + .035*min(1, abs(v)*4) - .19*crease*fold
                spot = Vector((n.x*size[0]*r, n.y*size[1]*r, n.z*size[2]*r))
                if squash:
                    spot = squash(spot)
                row.append(tuple(spot+Vector(centre)))
            rows.append(row)
        m.patch(rows, colour, True)
        return polish(m.place(0), .42, shine=.45)

    def crown(v):
        # A high back, a lower brow and a flat floor.
        v.z += .10*v.x*(1-abs(v.x)/16)
        if v.z < 0:
            v.z *= .70
        return v
    with posed(20, 22.3, lean=.06, tip=.12, scale=1.07):
        lobe((0, 0, 0), (14, 10, 10.8), .24, 3.3, grey, squash=crown)
        lobe((2.6, -5, -4.8), (8.6, 6, 4.3), .23, 8, grey)
        lobe((-8.6, 0, -7.6), (5.4, 6, 3.9), .01, 1, dark, 0)
        for k in range(4):
            line('6f625c', 6.2-abs(k-1.5)*.5, .34, (-13+.4*k, -6.4-1.25*k), (-9, -6-1.35*k), (-4.6, -6.8-1.1*k))
        m = Cloth()
        m.limb(dark, [(-2.5, 1, -6), (-3.4, .5, -11), (-6.6, .5, -17)], [3.3, 2.5, 1.9])
        m.weld()


def organizer(b, p):
    """Organization: a man in a trench coat going over the written plan."""
    backdrop(lambda x, z: mix((74, 44, 38), (156, 108, 82), (z+x*.6)/52))
    suns((2.8, 'fff0d8'), (1.2, 'e6eaff'), (.35, 'ffd8b0'), (1.6, 'ffe7c4'))
    olive = {'364b63': '80803c', '45423e': '8d8c48', '211b20': '38371d', '903930': '4a3a24',
             '3a2026': '4a3a24', 'b49670': '39371f', '2c3e67': '39371f'}
    person(12.4, -7.5, .55, 9, 0, suit=2, hat=3, tie=0, turn=.55, tip=.16, lean=.03, dye=olive,
           look=Features(jaw=.4))
    coat = Cloth()
    coat.limb('77773a', [(1, -14, 1), (9, -19, -1), (17, -22, 1)], [5, 4.4, 4])
    coat.weld().location.z = -40
    with posed(29.4, 14.2, y=-24, lean=.20, turn=-.18, tip=-.1):
        def curl(x, z):
            return 1.3*cos(x*.17)-1.1*sin(z*.13)
        m = portrait.Model()
        m.patch([[(x, curl(x, z), z) for x in [k*2-8.4 for k in range(10)]]
                 for z in [k*2-13 for k in range(14)]], 'fff8e6')
        m.place(0)
        def ruled(z, a, c, ink, w):
            m = portrait.Model()
            m.cord(ink, [(x, curl(x, z)-.2, z) for x in (a, (a+c)/2, c)], w)
            m.place(0)
        ruled(8.6, -5.4, 4.8, WINE, .9)
        for k in range(4):
            ruled(4-4*k, -2.4, 7-2.4*(k % 2), '7d6d5c', .6)
            ruled(4-4*k, -6.2, -4.8, RED, .9)
    hands = Cloth()
    # One hand holds the foot of the sheet, the other its far corner.
    hands.limb(SKIN, [(17, -22, 1), (20.6, -25, 2.6), (22.8, -28.5, 6)], [3, 2.4, 1.6])
    for k in range(3):
        hands.limb(SKIN, [(18+k, -22, 1-k), (23+k, -23, .6-k*1.1), (26+k, -24, .4-k)], [1.9, 1.7, 1.5])
    hands.weld().location.z = -40
    far = Cloth()
    for k in range(4):
        far.limb(SKIN, [(33.4+1.8*k, -22, 31.4-.5*k), (32.6+1.8*k, -27, 30-.6*k), (32+1.8*k, -27.5, 26.8-.8*k)], [1.5, 1.4, 1.1])
    far.limb(SKIN, [(34.4, -20, 32), (41, -20, 31)], 2.8)
    far.weld().location.z = -40


def trader(b, p):
    """Business: watches for sale from the lining of a coat."""
    backdrop(lambda x, z: mix((52, 106, 186), (18, 30, 82), (z-16)/22+.1*sin(x*.35)))
    suns((2.6, 'fff1dc'), (1.3, 'dfe8ff'), (.4, 'ffd2a0'), (1.8, 'fff0d0'))
    person(31.4, 3.4, .50, 13, 0, suit=4, hat=4, tie=3, turn=-.42, tip=.03, y=-4,
           dye={'b49670': 'f1e6cb', '211b20': '7a7f88'}, look=Features(smile=1, fullness=.6))
    # The open front hangs from the lifted arm.
    m = portrait.Model()
    m.patch([[(x, -15+1.1*sin(x*.8+j*.05)*(j/24)+.012*(x-14)**2, 21-j*1.15-.10*abs(x-13))
              for x in [k*.8-2 for k in range(36)]] for j in range(25)], '95604a')
    m.place(0).location.z = -40
    front = Cloth()
    front.limb('9298a0', [(32, -13, 11), (22, -16.5, 19), (11, -16.5, 21.6), (2.5, -16.5, 21)], [4.6, 3.3, 2.9, 2.7])
    front.limb('858b94', [(30, -13, 13), (28.6, -17, 5), (27.6, -17, -4)], [3.4, 3, 3.2])
    front.limb('858b94', [(38, -11, 12), (39, -13, -3)], [5, 5])
    front.weld().location.z = -40
    shirt = Cloth()
    shirt.limb('f1e6cb', [(33, -8, 12), (34, -10, -3)], 5)
    shirt.weld(.5).location.z = -40
    hand = Cloth()
    for k in range(4):
        hand.limb(SKIN, [(.6+2.3*k, -17, 23.4), (.8+2.3*k, -21, 21), (1+2.3*k, -20.5, 17.4)], [1.7, 1.6, 1.3])
    hand.weld().location.z = -40
    for x, z in ((5.4, 10.8), (13.8, 12), (21.8, 11), (9.6, 2.6), (18, 3)):
        line('e0a63e', 21, .42, (x-2.2, z+7-40), (x-1.1, z+4.8-40), (x, z+4-40))
        for colour, d, r in (('8a5317', 20, 8.4), ('f5bb42', 21, 7.6), ('fff6de', 22, 5.3)):
            polish(oval(colour, x, z-40, d, r, r, 1, .4), .25)
        oval('f5bb42', x, z+4.2-40, 21, 2.2, 2.2, 1)
        line(INK, 23.4, .42, (x, z+1.9-40), (x, z-40), (x+1.4, z-.8-40))


def revolver(b, p):
    """Firearms: a drawn revolver, sleeve and all."""
    backdrop(lambda x, z: mix((226, 40, 44), (92, 10, 20), (x*.9-z*.35+6)/38))
    suns((2.9, 'fff4e4'), (1.2, 'ffd2c4'), (.4, 'ffc09a'), (2.2, 'ffe0c8'))
    with posed(18.4, 23.4, lean=-.10, y=-6, turn=.10):
        def steel(obj, rough=.3):
            return polish(obj, rough, .25, .9)
        # Muzzle at -18, top strap level, butt swept back under the palm.
        steel(block(GUN, -8.6, 2.6, 1.2, 19, 3.8, 3.6, 1.5))
        steel(block('9babb7', -8.6, 3.5, 4.4, 18.4, 1.2, .8, .5))
        steel(block('39434d', -7, -.7, 1.8, 14, 2, 2.4, .9))
        steel(block(GUN, -16.6, 5.2, 2.2, 2.6, 2.4, 1.4, .5, .25))
        steel(block('2c333c', -18.1, 2.6, 1.6, .8, 2.3, 2.8, .4))
        steel(block(GUN, 4, 5.1, 1.2, 14, 2.2, 3.6, .8))
        steel(block(GUN, 4.6, -2.9, 1.2, 13.4, 3.2, 3.6, 1.2))
        steel(block(GUN, 9.6, 1, 1.2, 4.4, 8.6, 3.6, 1.4))
        steel(block('93a2ad', 3.2, 1.2, 0, 8.8, 8.2, 6.2, 2.6), .22)
        for z in (3, .7, -1.5):
            steel(block('303942', 2.2, z, 5.9, 5.6, 1.0, .6, .4))
        steel(block('5d6a75', 11, 5.8, 1.8, 2.2, 3.6, 2.2, .7, -.6))
        steel(line('3b444d', 2.8, .75, (1.4, -4.2), (1.5, -8), (4, -9.4), (7.4, -8.2), (8.8, -4.6)))
        steel(line('5d6a75', 2.8, .7, (5.6, -4), (4.6, -6), (5, -7.6)))
        slab('6a3218', .2, 5, [(8, -3), (13, -1), (18.6, -14), (17, -17), (11.4, -16)], 1.6)
        hand = Cloth()
        # Fingers come round the front strap; the thumb lies along the frame.
        for k in range(3):
            u, v = 9.6+1.05*k, -6-3.2*k
            hand.limb(SKIN, [(u+7, 2, v+.4), (u-.6, -1.5, v), (u-1.2, -5, v), (u+3, -7.4, v-.2), (u+6.2, -6.6, v-.6)],
                      [1.9, 1.8, 1.75, 1.65, 1.45])
        hand.limb(SKIN, [(17, 0, -2), (12, -2, -3.2), (7.6, -4, -4.6), (5.2, -4.2, -6.2)], [2, 1.7, 1.5, 1.2])
        hand.limb(SKIN, [(19.5, -4, -6), (16.4, -6.4, -1.4), (12.4, -6.6, .8), (9.4, -6.2, 1.8)], [2.9, 2.2, 1.7, 1.4])
        hand.limb(SKIN, [(17, 1, -4), (19.4, 0, -9), (20, 0, -13)], [3, 4.6, 4.4])
        hand.limb(SKIN, [(19, 0, -9), (26, 1, -13)], [4.4, 3.8])
        hand.weld(.3, 4)
        cuff = Cloth()
        cuff.limb('f6ecd6', [(24.4, 1, -11.8), (27, 1, -13.4)], [5.2, 5.6])
        cuff.weld(.35, 2)
        sleeve = Cloth()
        sleeve.limb('3a3f63', [(28.4, 1, -14), (38, 1, -19)], [6.6, 8])
        sleeve.weld(.4, 2)


def punch(b, p):
    """Fists: a right to the jaw."""
    backdrop(lambda x, z: mix((66, 84, 52), (154, 166, 96), (z+5*sin(x*.2))/40))
    suns((2.8, 'fff0da'), (1.3, 'e4ebff'), (.35, 'ffd4a8'), (2.2, 'fff0d0'))
    # The one who swings, in profile, and the one who stops it.
    person(4.6, .5, .45, 13, 1, suit=1, hat=2, turn=1.0, lean=.10, tip=.05, y=-2,
           dye={'703d36': 'a8362a', '364b63': '5d3d28'}, look=Features(jaw=1))
    person(26, -1.5, .49, 3, 1, suit=2, tie=2, turn=-.34, lean=.34, tip=-.16, y=8,
           dye={'364b63': '3f679c'}, look=Features(fullness=.8, tilt=-.1))
    arm = Cloth()
    arm.limb('a8362a', [(1, -14, 0), (9, -20, 2.4), (15.6, -22, 9.2)], [5.2, 4.6, 3.5])
    arm.weld(.35).location.z = -40
    cuff = Cloth()
    cuff.limb('f6ecd6', [(15.6, -22, 9.2), (17, -22, 10.8)], [3.5, 3.4])
    cuff.weld(.3, 2).location.z = -40
    fist = Cloth()
    fist.limb(SKIN, [(17, -22, 10.8), (20, -22, 14.2)], [2.6, 3.9])
    for k in range(4):
        u, v = 18.6+1.75*k, 17-1.7*k
        fist.limb(SKIN, [(u-1.4, -22, v-1.2), (u+1.4, -23.4, v+1.2), (u+.6, -26.2, v), (u-1.4, -26.4, v-1.8)],
                  [1.7, 1.75, 1.6, 1.3])
    fist.limb(SKIN, [(17.8, -25, 11.6), (20.2, -27.4, 12.4), (22.4, -28, 13)], [1.7, 1.5, 1.2])
    fist.weld(.28, 4).location.z = -40
    flare(22.4, 19.6, -14, [9.2 if i % 2 == 0 else 5 for i in range(18)],
          ((1, 'f28a1c'), (.82, 'ffd93c'), (.6, 'fffbe0')), .1)
    with posed(21.5, 36, lean=-.5, tip=.35, y=-8, scale=.30):
        m = portrait.Model()
        portrait.wardrobe.hat(m, 4)
        m.place(0).location.z = -66


def dagger(b, p):
    """Knives: thrown into the painted board."""
    backdrop(lambda x, z: (196, 178, 150))
    suns((3.2, 'fff4e0'), (.7, 'dfe8ff'), (.35, 'ffdcb4'), (1.4, 'fff0d8'))
    planks = ('c9b794', 'bda985', 'd2c2a1')
    for k in range(6):
        block(planks[k % 3], 20, 3+7*k-40, -14, 46, 6.7, 2, .5)
    with posed(25.5, 13.5, tip=.02):
        for k, (r, colour) in enumerate(((23, 'd99a2b'), (21, 'c8241c'), (16.2, 'fdf0d2'), (11.6, 'c8241c'), (7, 'fdf0d2'), (3, 'c8241c'))):
            oval(colour, 0, 0, -11+k*.55, 2*r, 2*r, .9, .25)
    # Tip buried in the bull. The handle comes towards us and up to the left.
    with posed(24.4, 14.4, y=6, lean=-.80, tip=.42, scale=1.24):
        polish(slab('b7c4cc', -.9, 1.8, [(-3.5, 17), (3.5, 17), (3.3, 6), (0, -2), (-3.3, 6)], .3), .25, 0, 1)
        polish(slab('ffffff', .92, .3, [(-3.3, 16.8), (-.3, 16.8), (-.1, 0), (-3, 6.2)], .1), .3, 0, .8)
        polish(slab('93a4af', .92, .3, [(3.3, 16.8), (.3, 16.8), (.1, 0), (3, 6.2)], .1), .3, 0, .8)
        polish(block('dba23e', 0, 18, -2, 11.5, 2.4, 4, .9), .3, .3)
        m = Cloth()
        m.limb('5a2c1b', [(0, 0, 19.6), (0, 0, 24), (0, 0, 29.4)], [2.3, 2.9, 2.4])
        m.weld(.3, 2)
        for z in (22, 24.6, 27.2):
            m = portrait.Model()
            m.cord('2f1710', [(2.95*cos(a), 2.95*sin(a), z) for a in (k*tau/20 for k in range(21))], .42)
            m.place(0)
        polish(oval('d9a03c', 0, 31, -2.6, 5.6, 4.6, 5.2, 1.8), .3, .3)


def arson(b, p):
    """Arson: a struck match by the petrol can."""
    backdrop(lambda x, z: mix((104, 88, 90), (18, 28, 78), (sqrt((x-9)**2+(z-24)**2)-5)/17))
    suns((1.9, 'e4e8f4'), (1.0, 'b9c6f0'), (.25, 'ffb070'), (1.4, 'd8e0ff'))
    lamp(11, -16, 22, 'ffb35a', 5200, 2.5)
    b.block(-2, 36, 42, 42, '2a2634')
    green, deep, bright = '98a63c', '636d2a', 'c0cc58'
    with posed(28, 2.6, turn=.42, tip=.10, scale=1.12):
        def tin(*args):
            return polish(block(*args), .4, .05, .5)
        tin(green, 0, 11.5, -5, 19.5, 23, 10, 1.7)
        # A pressed border round a stamped maker's disc.
        for z in (3, 20):
            tin(bright, 0, z, 5, 15.6, 1.5, .9, .45)
        for x in (-7.2, 7.2):
            tin(bright, x, 11.5, 5, 1.5, 17.6, .9, .45)
        # Spout with a brass cap, and the carrying handle beside it.
        tin(deep, -5.4, 24.4, -3, 5.4, 3, 5.4, .8)
        polish(block('e2a83c', -5.4, 27, -3.4, 6.4, 3.2, 6.4, 1), .3, .2)
        line(deep, 0, 1.25, (.6, 23), (1.4, 28.4), (7.4, 28.4), (8.4, 23))
        polish(oval('c2331f', 0, 11.5, 5.2, 10, 10, .9, .3), .4)
        polish(slab('f6dfa0', 6, .5, [(-1.9, 8.4), (1.9, 8.4), (3, 10.4), (2.2, 12.6), (0, 15.6), (-2.2, 12.6), (-3, 10.4)], .2), .5)
    # The match crosses the corner. Four flat tongues make its flame.
    line('f0d09a', 30, 1.2, (23, -43), (10.8, -24.6))
    line('6b4630', 30.3, 1.25, (13.2, -28.3), (10.8, -24.6))
    oval('4a1d16', 10.2, -23.6, 30, 4, 4.8, 2.4, 1.1)
    hand = Cloth()
    hand.limb(SKIN, [(30, -24, -3), (24, -29, .4), (19.6, -33.5, 4.8)], [3.8, 2.9, 2.2])
    hand.limb(SKIN, [(15.4, -22, -6), (14, -27, -1.6), (15.8, -30, 3)], [3.6, 2.9, 2.2])
    hand.weld().location.z = -40
    for k, (w, h, colour) in enumerate(((6.6, 24, 'e2531a'), (5.1, 19, 'ff9a1c'), (3.5, 13.6, 'ffd93c'), (2, 8, 'fffbe2'))):
        rim = []
        for side in (-1, 1):
            for i in range(25):
                t = i/24
                rim.append((9.8+side*w*sin(pi*t**.62)**.9*(1-.25*t)+2.6*sin(t*2.6)*t, 13.6+.5*k+h*t))
            rim[-25:] = rim[-25:][::side]
        rim = rim[25:] + rim[:25]
        p.mark([(x, 40-z) for x, z in rim], colour, .3, colour)


def plunger(b, p):
    """Explosives: both hands on the blasting box."""
    backdrop(lambda x, z: mix((40, 36, 48), (66, 78, 118), (z+abs(x-20)*.7-6)/34))
    suns((2.7, 'fff0da'), (1.0, 'd8e2ff'), (.4, 'ffcfa0'), (1.8, 'ffe9c8'))
    # Waistcoat and hanging tie of the man leaning over it.
    chest = Cloth()
    chest.limb('7a5234', [(2, 8, 46), (6, 6, 32), (10, 8, 14)], [8, 8, 7])
    chest.limb('7a5234', [(38, 8, 46), (34, 6, 32), (30, 8, 14)], [8, 8, 7])
    chest.weld(.5).location.z = -40
    slab('f4ead2', -9, 1, [(13, -8), (27, -8), (28, 4), (12, 4)], .3)
    slab('8a2c2c', -7, 1, [(18.6, 4), (21.6, 4), (22.8, -12), (20.4, -15), (17.8, -12)], .4)
    with posed(20, 1, turn=.38, tip=.24):
        def tin(*args, **kw):
            return polish(block(*args, **kw), .34, .05, .7)
        tin('b3231c', 0, 7.4, -7, 22, 14.4, 14, 1)
        tin('d8402e', 0, 14.8, -7.6, 23.4, 1.7, 15.2, .6)
        tin('7f1814', 0, .4, -7.6, 23.4, 1.8, 15.2, .6)
        for x in (-10.2, 10.2):
            for z in (2.6, 13):
                polish(block('e4ab43', x, z, 6.8, 3, 3, .8, .4), .3, .3)
        tin('f6dfa6', 0, 7.6, 7, 12.6, 6.6, .5, .3)
        slab('2a1d1b', 7.5, .4, [(1.6, 10.4), (-3, 7), (-.4, 7), (-1.8, 4.6), (3, 8.2), (.4, 8.2)], .1)
        for x in (-7.6, 7.6):
            polish(block('e4ab43', x, 17.2, -5.6, 2.6, 3.6, 2.6, .8), .3, .3)
        polish(block('5c666e', 0, 18.4, -1.5, 2.7, 10, 2.7, .8), .3, .3)
        line('f0b429', 8, .72, (-7.6, 18), (-11, 15.6), (-13, 9), (-12, 2), (-15, -2))
        line('f0b429', 8, .72, (7.6, 18), (11.4, 15.4), (13.4, 8), (12, 1), (16, -3))
        polish(block('c42a20', 0, 23.4, -2, 28, 3.6, 3.6, 1.5), .34)
        for side in (-1, 1):
            hand = grip(SKIN, -side, 2.15)
            hand.limb(SKIN, [(0, 4.6, 6.4), (side*1.4, 6.4, 10.6)], [3, 2.7])
            obj = hand.weld(.28, 4)
            obj.location = side*7.6, 0, 23.4
            cuff = Cloth()
            cuff.limb('f6ecd6', [(side*8.9, 6.4, 33), (side*9.6, 7, 35)], [3.8, 4.1])
            cuff.weld(.35, 2)
            sleeve = Cloth()
            sleeve.limb('9a6840', [(side*9.6, 7, 36), (side*14, 9, 46)], [5, 6.8])
            sleeve.weld(.4, 2)


def squeeze(b, p):
    """Intimidation: a small man between two large ones."""
    backdrop(lambda x, z: mix((226, 146, 58), (255, 226, 74), (z-16)/20))
    suns((2.8, 'fff0d2'), (1.2, 'ffeedc'), (.4, 'ffc890'), (2.4, 'ffe9a8'))
    for x, y, w in ((-1, 14, 6), (13, 17, 6), (20, 13, 7), (35, 16, 7)):
        b.box(x, y, w, 28, 'c98842', 'b8763a', .5)
    person(2.4, -.6, .46, 20, 0, suit=0, hat=5, turn=.60, tip=.14, lean=.10, y=6,
           dye={'27263a': '3b4c74', '353132': '2f3552', 'b49670': 'c9b27a'}, look=Features(jaw=1.2, fullness=.8))
    person(38, .4, .48, 11, 2, suit=1, hat=0, turn=-.60, tip=.16, lean=-.10, y=6,
           dye={'703d36': '7a432c', '27263a': '5c2a22', '211b20': '241816'}, look=Features(jaw=1.2, fullness=1))
    person(20, -6.4, .43, 18, 4, suit=6, tie=0, turn=.06, tip=.12, y=-12,
           dye={'3a514f': 'a6a39c', '211b20': '7d7a75'}, look=Features(fullness=-.6))
    # One heavy hand on each shoulder.
    for side, skin, cloth, x in ((-1, TAN, '3b4c74', 8.6), (1, SKIN, '7a432c', 31.4)):
        arm = Cloth()
        arm.limb(cloth, [(x+side*10, -20, -2), (x+side*4.4, -26, 3.4)], [5.4, 4])
        arm.weld(.4).location.z = -40
        cuff = Cloth()
        cuff.limb('f6ecd6', [(x+side*4.2, -26, 3.6), (x+side*3, -26.6, 4.6)], [3.9, 3.6])
        cuff.weld(.3, 2).location.z = -40
        hand = Cloth()
        hand.limb(skin, [(x+side*2.6, -27, 4.8), (x-side*.6, -27.5, 6)], [3, 3])
        for k in range(4):
            hand.limb(skin, [(x-side*(.6+.2*k), -28, 7.9-1.6*k), (x-side*(3.6+.2*k), -28.6, 7.2-1.6*k),
                             (x-side*(5.4-.2*k), -27.4, 5.8-1.5*k)], [1.45, 1.4, 1.1])
        hand.weld(.28, 4).location.z = -40


def getaway(b, p):
    """Driving: a red saloon swinging out of the street."""
    from vehicles import render as motor

    def wash(x, z):
        if z < 12:
            return mix((104, 94, 90), (74, 66, 68), (z+2)/14)
        return mix((236, 190, 112), (170, 118, 78), (z-12)/28)
    backdrop(wash)
    suns((2.7, 'fff2dc'), (2.3, 'eef2ff'), (.6, 'ffd0a0'), (2, 'ffe6c0'))
    # Blocks fall away down the street towards the kerb.
    b.shape('8d5537', (-1, -1), (13, 8), (13, 28), (-1, 34), ink='5a3527', weight=.6)
    for x, top, foot in ((1, 6, 13), (5.4, 8.6, 14.8), (9.4, 11, 16.6)):
        for k in range(2):
            y = top+k*(foot-top+2)
            b.shape('3a2b2c', (x, y), (x+2.6, y+1.4), (x+2.6, y+6.4), (x, y+6), ink='e0ab6c', weight=.5)
    b.shape('c9b392', (-1, 34), (13, 28), (15, 28), (3, 41), (-1, 41), ink='6b594a', weight=.5)
    motor.motor_paints()
    b.shape('2c2527', (3, 33), (14, 30), (38, 32), (39, 39), (22, 40), (10, 38), ink='2c2527')
    with posed(20.2, 4.6, tip=.13):
        motor.chassis = bpy.data.objects.new('Chassis', None)
        bpy.context.scene.collection.objects.link(motor.chassis)
        enamel = motor.paint('Getaway', (.66, .014, .016), .1, .25)
        trim, motor.dark = motor.dark, enamel
        motor.build('sedan', enamel)
        motor.dark = trim
        motor.chassis.matrix_world = Matrix.Rotation(-tau/4+.44, 4, 'Z') @ Matrix.Scale(12.6, 4)


def shade_on_wall(b, p):
    """Stealth: only a shadow passes along the bricks."""
    key, fill, foot, rim = suns((3.1, 'ffe2b8'), (.62, 'b9c4e8'), (.22, 'ffcf9a'), (0, 'ffffff'))
    key.data.angle = .035
    key.rotation_euler = Vector((-.62, -1, .14)).to_track_quat('Z', 'Y').to_euler()
    backdrop(lambda x, z: (96, 70, 58))
    slab('b19a80', -21, 1, [(-3, -43), (43, -43), (43, 3), (-3, 3)], .1)
    reds = ('b0653f', 'a25835', 'bd7449', '96502f', 'b86c42')
    for row in range(7):
        for col in range(-1, 5):
            x = col*12.4+(6.2 if row % 2 else 0)+4
            block(reds[(row*3+col*2) % 5], x, row*6.3+1.6-40, -20.4, 11.5, 5.4, 1.4, .45)
    # The man himself keeps out of the picture, between the lamp and the wall.
    # In profile to the lamp: brim, nose and a turned-up collar.
    d, scale, turn = 34, .45, 1.02
    man = person(18-.62*d, .5+.14*d, scale, 7, 0, suit=0, hat=3, turn=turn, y=20-d)
    m = portrait.Model()
    m.loft('27263a', [(59, .1, .1, 0), (59, 29, 31, -1), (61.4, 29, 31, -1), (61.4, .1, .1, 0)],
           lambda x, y, z, t: (x, y, z+.004*x*x-1.6*max(0, cos(t))))
    m.loft('27263a', [(8, 23, 19, 0), (16, 17, 15, 1), (31, 18, 17, 3), (31.4, 16, 15, 3)],
           lambda x, y, z, t: (x, y, z-(7*max(0, cos(t)) if z > 20 else 0)))
    brim = m.place(0)
    brim.matrix_world = man.matrix_world.copy()
    for obj in (man, brim):
        obj.visible_camera = obj.visible_diffuse = obj.visible_glossy = False


KEYS = (mind, organizer, trader, revolver, punch, dagger, arson, plunger, squeeze, getaway, shade_on_wall)

