# SPDX-License-Identifier: GPL-3.0-or-later
"""An alternative sitting for the eight organiser tabs and Help.

Run in Blender 5.2: -P tab_models.py -- OUT [subject ...]

One Blender unit is one printed pixel of the 800 book. The camera is level and
orthographic: X runs right, Z up from the middle of the picture, Y away from the
lens. The 640 book gets its own exposure of every set, framed for its flatter
opening, with the finest marks left out. People use the portrait rig (blender/portraits).
tab_sitting.py takes each opening out of the middle of its frame and prints it.
"""
from math import cos, pi, radians, sin
from pathlib import Path
from random import Random
import sys

import bpy
from mathutils import Vector

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1]/'blender')]
import numpy as np

import key_models as kit
import news_page
import tab_hand
import tab_profile
from key_models import ball, cast, cord, curve, foil, fuse, ink, loft, mesh, plate, seat
from portraits import classic, painted_trio, render as portrait
from tab_frames import FRAMES, HELP, UNIT
from vehicles.render import remove_stamps

GOLD = ((.02, '#6b3a08'), (.30, '#b06a1c'), (.52, '#eaa52c'), (.68, '#f8c75a'), (.90, '#fff0bd'))
BRASS = ((.0, '#3d2410'), (.28, '#80552a'), (.52, '#c08f48'), (.76, '#ecd08c'), (.93, '#fff6d2'))
STEEL = ((.0, '#22262e'), (.30, '#565c62'), (.55, '#9aa09c'), (.78, '#d8d8cc'), (.93, '#fffdf0'))


# --- light and cloth -------------------------------------------------------

def sun(way, power, tint=(1, 1, 1), angle=12):
    data = bpy.data.lights.new('Lamp', 'SUN')
    data.energy, data.color, data.angle = power, tint, radians(angle)
    lamp = bpy.data.objects.new('Lamp', data)
    lamp.rotation_euler = Vector(way).to_track_quat('Z', 'Y').to_euler()
    kit.coll.objects.link(lamp)


def key(power, way=None, fill=None, room=None):
    """Trim the two standing lamps and the room of the shared key studio."""
    lamps = [o for o in kit.coll.objects if o.type == 'LIGHT']
    lamps[0].data.energy = power
    if way:
        lamps[0].rotation_euler = Vector(way).to_track_quat('Z', 'Y').to_euler()
    if fill is not None:
        lamps[1].data.energy = fill
    if room is not None:
        kit.scene.world.node_tree.nodes['Background'].inputs['Strength'].default_value = room


def backdrop(stops, at=(0, 0), reach=(48, 30), y=70, mottle=.10):
    """An unlit painted cloth: a pool of light with a little brush texture."""
    mat = bpy.data.materials.new('Cloth')
    mat.use_nodes = True
    tree = mat.node_tree
    tree.nodes.clear()
    add, link = tree.nodes.new, tree.links.new
    place, scale, size, noise = (add('ShaderNodeNewGeometry'), add('ShaderNodeMapping'), add('ShaderNodeVectorMath'),
                                 add('ShaderNodeTexNoise'))
    scale.inputs[1].default_value = (-at[0]/reach[0], 0, -at[1]/reach[1])
    scale.inputs['Scale'].default_value = (1/reach[0], 0, 1/reach[1])
    size.operation = 'LENGTH'
    noise.inputs['Scale'].default_value, noise.inputs['Detail'].default_value = .16, 3
    stir, ramp, glow, out = add('ShaderNodeMath'), add('ShaderNodeValToRGB'), add('ShaderNodeEmission'), add(
        'ShaderNodeOutputMaterial')
    stir.operation = 'MULTIPLY_ADD'
    stir.inputs[1].default_value = mottle*2
    bias = add('ShaderNodeMath')
    bias.operation, bias.inputs[1].default_value = 'ADD', -mottle
    link(place.outputs['Position'], scale.inputs['Vector'])
    link(place.outputs['Position'], noise.inputs['Vector'])
    link(scale.outputs[0], size.inputs[0])
    link(size.outputs['Value'], bias.inputs[0])
    link(noise.outputs['Fac'], stir.inputs[0])
    link(bias.outputs[0], stir.inputs[2])
    link(stir.outputs[0], ramp.inputs['Fac'])
    link(ramp.outputs['Color'], glow.inputs['Color'])
    link(glow.outputs[0], out.inputs['Surface'])
    marks = ramp.color_ramp.elements
    while len(marks) < len(stops):
        marks.new(.5)
    for mark, (spot, colour) in zip(marks, stops):
        mark.position, mark.color = spot, (*kit.linear(colour), 1)
    return mesh([(-60, y, -40), (60, y, -40), (60, y, 40), (-60, y, 40)], [(0, 1, 2, 3)], mat, line=0)


def block(x0, x1, z0, z1, y, depth, material, root=None, **kw):
    return plate([(x0, z0), (x1, z0), (x1, z1), (x0, z1)], y, depth, material, root, **kw)


def rows(x0, x1, top, pitch, count, y, colour, root, seed, height=.55, ragged=True):
    """Lines of type, as a compositor would block them in."""
    pick, dark = Random(seed), ink(colour, .9, glow=.6)
    for i in range(count):
        z = top-i*pitch
        short = (x1-x0)*pick.uniform(.0, .3) if ragged and i % 4 == 3 else 0
        block(x0, x1-short, z-height*pitch, z, y, .05, dark, root, bevel=0, line=0)


# --- people ----------------------------------------------------------------

# The card portraits carry a large head on a cropped bust. With the shoulders in
# view that looks like a puppet, so these figures get a natural head: width, depth,
# height, and how far the chin sinks towards the collar.
HEAD, CHIN, SINK = (.73, .77, .77), 24, 2.5
EYES = CHIN+(47-CHIN)*HEAD[2]-SINK

def dress(m, cloth, facing, linen, silk, bow=False, vest=None):
    """Coat, two folded lapels and a shirt front in the portrait's own frame."""
    m.loft(cloth, classic.smooth([(-34, 39, 22, 1), (-4, 40, 22, 1), (8, 37, 20, 0), (14, 31, 18, 0),
                                  (18, 20, 15, 0), (22, 11, 11, 0), (22, .1, .1, 0)]))
    m.patch([[(-w, y, z), (0, y-2, z-2 if z == 22 else z), (w, y, z)] for w, y, z in
             [(4, -24, -34), (6, -23, -13), (9, -22, 4), (12, -18, 15), (10, -13, 22)]], linen)
    if vest:
        m.patch([[(-w, y, z), (0, y-2, z-low), (w, y, z)] for w, y, z, low in
                 [(9, -25, -34, 0), (10, -25, -13, 0), (12, -24, 3, 9)]], vest)
    for s in (-1, 1):
        def fold(colour, *lines):
            m.patch([[(s*x, y, z) for x, y, z in line] for line in lines], colour)
        fold(facing, ((4, -28, -34), (12, -26, -34)), ((6, -29, -16), (17, -25, -15)),
             ((10, -28, -2), (23, -22, 0)), ((13, -25, 9), (27, -19, 11)), ((12, -23, 13), (18, -21, 12)))
        fold(cloth, ((12, -25, 11), (24, -19, 15)), ((10, -17, 23), (16, -16, 21)))
        m.cord(classic.shade(facing, 1.35), [(s*6, -30, -16), (s*10, -29, -2), (s*26, -20, 10)], [.1, .5, .1])
        # shirt collar points
        m.patch([[(s*6, -25, 7), (s*6.2, -25, 7)], [(s*1.5, -24, 16), (s*12, -21, 14)],
                 [(s*8, -13, 24), (s*11, -12, 23)]], linen)
        if bow:
            m.patch([[(s*1, -28, 10), (s*10, -26, 6.5)], [(s*1, -29, 12.5), (s*11, -27, 12.5)],
                     [(s*1, -28, 15), (s*10, -26, 18)]], silk)
    if bow:
        m.bead(classic.shade(silk, .7), 0, -29, 12.5, 2.2, 1.8, 2.8)
    else:
        m.loft(silk, [(-34, 5, 1.5, -27), (-8, 5, 1.5, -27), (4, 3.6, 1.6, -26), (11, 2.2, 1.4, -25)])
        m.loft(silk, [(10, 2.4, 1.4, -25), (15, 4.4, 3, -24), (17, 3.4, 2, -23), (17, .1, .1, -23)])


def face(m, skin, hair, f, k, age=False, broad=False, brow=None):
    """The classic portrait head with the few marks that survive at eight pixels a side."""
    front, eye = classic.head(m, f, skin, False, age, broad)
    classic.eyes(m, f, k, False, hair, skin, front, eye)
    classic.lips(m, f, k % 4, skin, hair, False, front)
    for s in (-1, 1):
        # A narrow dark iris under a heavy lid. No white dot: it turns into a doll's eye.
        m.bead('2a1a16', *front(s*eye, 46.8, 1.0), 1.25, .4, .8)
        m.cord(classic.shade(skin, .55), [front(s*(eye+2.9*t), 48.1+.35*(1-t*t), .7) for t in (-1, -.4, .4, 1)],
               [.15, .55, .55, .15])
        m.cord(brow or hair, [front(s*(3+3.2*t), 50.2+(.8-.7*abs(t-1.4))+f.tilt*8*s*t, .7) for t in (0, 1, 2, 3)],
               [.4, .75, .6, .15])
    return front, eye


def complexion(colour, beard):
    """Weathered skin: uneven tone, a warmer middle of the face and a shaved jaw."""
    mat = next((m for m in bpy.data.materials if m.name == colour), None)
    if mat is None or mat.get('weathered'):
        return
    mat['weathered'] = True
    tree = mat.node_tree
    add, link = tree.nodes.new, tree.links.new
    shader = tree.nodes['Principled BSDF']
    shader.inputs['Roughness'].default_value, shader.inputs['Specular IOR Level'].default_value = .7, .12
    base = tuple(shader.inputs['Base Color'].default_value)
    spot, split, noise = add('ShaderNodeTexCoord'), add('ShaderNodeSeparateXYZ'), add('ShaderNodeTexNoise')
    noise.inputs['Scale'].default_value, noise.inputs['Detail'].default_value = .22, 4
    link(spot.outputs['Object'], split.inputs[0])
    link(spot.outputs['Object'], noise.inputs['Vector'])

    def zone(low, high, strength, tint, before):
        ramp, blend = add('ShaderNodeMapRange'), add('ShaderNodeMix')
        ramp.inputs['From Min'].default_value, ramp.inputs['From Max'].default_value = low, high
        ramp.inputs['To Max'].default_value = strength
        blend.data_type = 'RGBA'
        link(split.outputs['Z'], ramp.inputs['Value'])
        link(ramp.outputs[0], blend.inputs[0])
        if isinstance(before, tuple):
            blend.inputs[6].default_value = before
        else:
            link(before, blend.inputs[6])
        blend.inputs[7].default_value = (*(v*k for v, k in zip(base, tint)), 1)
        return blend.outputs[2]
    jaw = zone(31.5, 27, beard, (.42, .40, .43), base)
    patchy = add('ShaderNodeMix')
    patchy.data_type, patchy.blend_type = 'RGBA', 'MULTIPLY'
    tone = add('ShaderNodeValToRGB')
    tone.color_ramp.elements[0].position, tone.color_ramp.elements[0].color = .32, (.66, .52, .46, 1)
    tone.color_ramp.elements[1].position, tone.color_ramp.elements[1].color = .62, (1, 1, 1, 1)
    link(noise.outputs['Fac'], tone.inputs['Fac'])
    patchy.inputs[0].default_value = .8
    link(jaw, patchy.inputs[6])
    link(tone.outputs[0], patchy.inputs[7])
    link(patchy.outputs[2], shader.inputs['Base Color'])


def profile_coat(m, cloth, linen):
    """Shoulders seen from the side: a flat back, a full chest and a turned-up collar."""
    def side(x, y, z, t):
        return x*.8, y*(.86 if y > 0 else 1.32), z-3.5
    m.loft(cloth, classic.smooth([(-34, 34, 21, 0), (-6, 34, 21, 0), (6, 31, 20, 0), (13, 23, 16.5, 0), (18, 13, 11.5, 0),
                                  (21, 9, 8.6, .5), (21, .1, .1, 0)]), side, 72)
    slope = lambda x, y, z, t: (x, y, z-3-7*max(0, cos(t))**1.3)
    m.loft(linen, [(17, 8.9, 9, .4), (23.6, 7.6, 7.7, .4), (24, 7, 7.1, .4)], slope, 64)
    m.loft(classic.shade(cloth, 1.25), [(12, 14.5, 13.5, .4), (18, 10.8, 10.8, .5), (22, 9.3, 9.5, .5), (22.3, 8.4, 8.6, .5)],
           lambda x, y, z, t: (x, y, slope(x, y, z, t)[2]+2.6*max(0, -cos(t))), 64)


def sitter(at, scale, turn, skin, hair, f, k, *, hat=None, slant=0., hairdo=None, line=.12, extra=None, nod=0.,
           body=None, trunk=None, beard=.5, **kw):
    m = portrait.Model()
    front, eye = face(m, skin, hair, f, k, **kw)
    if hairdo is not None:
        classic.hairdo(m, f, hairdo, hair, False, kw.get('age', False))
    elif hat:
        # Cropped sides below the band, tapering into the nape.
        m.loft('hair:'+hair, classic.smooth([(35, 5, 5, 10), (39, 10, 9, 8.6), (44, 14.6, 13, 6.8), (50, 16.4, 17, 4),
                                             (58, 17.2, 19, 2.5)]), n=72)
    if extra:
        extra(m, front, eye)
    if hat:
        start = len(m.vertices)
        painted_trio.fedora(m, *hat, slant)
        m.vertices[start:] = [(x*.95, y*.95, z-.20*max(0, z-58)) for x, y, z in m.vertices[start:]]
    m.vertices = [(x, y*cos(nod)-(z-30)*sin(nod), 30+(z-30)*cos(nod)+y*sin(nod)) for x, y, z in m.vertices]
    # Bring the jaw in below the cheekbones.
    m.vertices = [(x*HEAD[0]*(1-.13*min(1, max(0, 44-z)/20)), y*HEAD[1], CHIN+(z-CHIN)*HEAD[2]-SINK) for x, y, z in m.vertices]
    m.vertices = [(x*cos(turn)-y*sin(turn), x*sin(turn)+y*cos(turn), z) for x, y, z in m.vertices]
    m.loft(classic.shade(skin, .84), [(12, 11, 10, 0), (20, 8.4, 8.2, 1), (31, 7.6, 7.6, 3)])
    trunk = turn*.45 if trunk is None else trunk
    if body:
        start = len(m.vertices)
        body(m)
        m.vertices[start:] = [(x*cos(trunk)-y*sin(trunk), x*sin(trunk)+y*cos(trunk), z)
                              for x, y, z in m.vertices[start:]]
    obj = m.place(at[0])
    complexion(skin, beard)
    obj.scale = (scale,)*3
    obj.location = (at[0], at[1], at[2]-EYES*scale)  # eyes at the given height
    if line:
        rim(obj, line)
    return obj


def rim(obj, width):
    """One dark contour round a many-coloured figure."""
    hull = obj.modifiers.new('Keyline', 'SOLIDIFY')
    hull.thickness, hull.offset, hull.use_flip_normals = width/obj.scale.x, 1, True
    hull.use_rim, hull.material_offset = False, len(obj.data.materials)
    obj.data.materials.append(kit.keyline())


# --- small props -----------------------------------------------------------

def dollar(at, height, root=None, small=False, tilt=0):
    root = seat(at, height/19.6, (0, tilt, 0)) if root is None else root
    kit.dollar(0, 0, 7.1, 7.9, 3.3 if small else 2.9, foil(*GOLD), root, reach=1.6, bar=kit.lit_gold(), bar_width=2.7 if small else 2.4)
    return root


# --- the eight tabs --------------------------------------------------------

def trio(small):
    # Three hats against a doorway of light: the one behind stands tallest.
    key(3.9, (-1.0, -.95, .55), .4, .5)
    sun((1.3, .75, .5), 1.7, (1, .84, .64), 10)
    sun((-1.2, .9, .8), 1.8, (.70, .84, 1), 10)
    backdrop([(0, '#ffeccc'), (.34, '#ead0ae'), (.62, '#a39a88'), (1, '#56544e')], (9, 9), (50, 32))
    F = classic.Features
    sitter((-.5, 16, 10.8), .50, .10, 'e6b08c', '2a1712', F(-.2, .8, .2, smile=-.2), 0, hat=('7d1f1d', '2a0f12'), age=True,
           slant=.05, body=lambda m: dress(m, '6a1618', '9c2020', 'fff6e2', '17161c', bow=True))
    sitter((-23, -6, 6.2), .52, .26, 'e0a077', '3a2016', F(.6, 1.4, .5, smile=-.3), 3, hat=('94785a', '3b1f16'), age=True, beard=.35,
           slant=-.10, broad=True, body=lambda m: dress(m, 'a5825c', 'bb9a72', 'f7ead0', 'a01f1c'))
    sitter((23, -8, 5.4), .52, -.28, 'e6b08a', '2c1a15', F(-.5, .2, -.1, smile=-.4), 1, hat=('6e5a40', '241a14'), age=True, beard=.8,
           slant=.09, body=lambda m: dress(m, '3b4c3a', '2b3a2d', 'f3e6cb', 'd08a2c', vest='6d4630'))


def spectacles(m, front, eye):
    wire = '4a3520'
    for s in (-1, 1):
        ring = [(s*7.1+4.7*cos(t), -20.3, 46+4.2*sin(t)) for t in (i*pi/20 for i in range(41))]
        m.cord(wire, ring, .42)
        m.cord(wire, [(s*11.8, -20, 47), (s*17, -8, 49), (s*17.4, 0, 50)], .35)
    m.cord(wire, [(-2.4, -20.6, 46.6), (0, -21.6, 47.8), (2.4, -20.6, 46.6)], .4)


def tufts(m, front, eye):
    """Bald on top, with white hair standing out over the ears."""
    grey = 'hair:e4e0d6'
    m.loft(grey, classic.smooth([(35, 6, 6, 9), (40, 12, 10, 8), (46, 16, 14, 6.4), (52, 17.6, 16.4, 4.6), (57, 17.7, 16.2, 5),
                                 (60, 16.4, 14.8, 5.6)]),
           lambda x, y, z, t: (x*(1+.02*sin(23*t)), y*(1+.02*sin(19*t)), z), 128)
    for s in (-1, 1):
        for i in range(6):
            m.cord(('f4f1e8', 'd2cdc0')[i % 2], [(s*(15.2+.2*i), -5.5+i*.5, 57.5-i*1.8), (s*(20.4-.2*i), -1+i, 56.4-i*2),
                                                 (s*(20-.3*i), 6, 53-i*2)], [.3, 1.5, .5])
    spectacles(m, front, eye)


def sheet(root, w, h, y, seed, small, total='#b3261c'):
    """A ruled page of accounts, centred on its seat."""
    block(-w/2+1, w/2+1.2, -h/2-1, h/2-1, y+.7, .3, ink('#cdb68a', .8), root, bevel=0, line=.35)
    block(-w/2, w/2, -h/2, h/2, y, .3, ink('#fffaea', .8, glow=.25), root, bevel=0, line=.45)
    pick, pitch = Random(seed), 2.6 if small else 2.15
    n = int((h-4)/pitch)
    block(-w/2+1.6, w/2-6, h/2-2.6, h/2-1.2, y-.2, .05, ink(total, .9, glow=.5), root, bevel=0, line=0)
    for i in range(n):
        z = h/2-4.6-i*pitch
        wide = pick.uniform(.35, .55)*w
        block(-w/2+1.6, -w/2+1.6+wide, z-.42*pitch, z, y-.2, .05, ink('#6f6457', .9, glow=.5), root, bevel=0, line=0)
        block(w/2-5.6+pick.uniform(0, 1.2), w/2-1.5, z-.42*pitch, z, y-.2, .05, ink('#3f4754', .9, glow=.5), root,
              bevel=0, line=0)


def audit(small):
    key(3.4, (-1.05, -.9, .8), .3, .48)
    sun((1.2, .8, .4), 1.6, (1, .82, .55), 10)
    backdrop([(0, '#fff6da'), (.45, '#efd9ab'), (.75, '#c9a878'), (1, '#8a6a4c')], (12, 10), (58, 40), mottle=.05)
    rule = ink('#a58a66', .9, glow=.7)
    step = 5.2 if small else 4
    for i in range(int(80/step)+1):
        block(-40+i*step-.2, -40+i*step+.2, -22, 22, 66, .1, rule, line=0, bevel=0)
    for i in range(int(44/step)+1):
        block(-41, 41, -20+i*step-.2, -20+i*step+.2, 66, .1, rule, line=0, bevel=0)
    # The takings, climbing off the page.
    path = [(-41, 5), (-10, 4), (-4, 5), (3, 1), (13, 14), (17, 2), (22, 9), (26, 4), (30, 6), (33, -1), (40, 15.5)]
    red = ink('#cf2318', .4, glow=.35)
    cord([(x, 40, z) for x, z in path], .7 if small else .55, red, line=0, n=10)
    sitter((-21.5, 0, 6), .60, .34, 'e8ab82', 'f1ecdf', classic.Features(.9, -.1, 1., smile=.7), 1, age=True, broad=True, beard=.25,
           brow='c9c4b8', extra=tufts, nod=.10, body=lambda m: dress(m, '5a4630', '6d5639', 'fffaf0', '1f4f3c', bow=True, vest='8c5a2c'))
    right = seat((14.5, -14, -13.5), 1, (0, 12, 0))
    sheet(right, 19, 25, 0, 4, small)
    front = seat((29, -20, -13.5), 1, (0, 24, 0))
    sheet(front, 20, 27, 0, 9, small, '#24563f')
    dollar((-1.6, -10, 10.2), 13, small=small, tilt=22)


def pan(root, small):
    """The loaded pan of a balance: a beam above, three chains and a heap of coin."""
    brass, gold = foil(*BRASS), foil(*GOLD)
    cord([(-24, 4, 21.5), (-8, 4, 19.6), (0, 4, 18.4), (3, 4, 18.0)], lambda t: 1.9-.7*t, brass, root, line=.45)
    ball((0, 2, 16.2), (1.5, 1.5, 1.7), brass, root, line=.4)
    wire = foil((.0, '#6b4a1e'), (.5, '#d0a04e'), (.9, '#fff0bd'))
    for x, y in ((-13.4, 0), (13.4, 0), (-2.2, 5)):
        cord([(0, 2, 15.4), (x, y, -10.4)], .62 if small else .5, wire, root, line=.3, n=8)
    loft([(-17.2, 0, 0, 4.4, 3), (-16.2, 0, 0, 8.6, 5), (-14, 0, 0, 12, 7), (-11.2, 0, 0, 14, 8), (-10.4, 0, 0, 14.2, 8)], brass, root, line=.5)
    pick = Random(8)
    for x, count in ((-8.4, 2), (-4.2, 3), (4.6, 3), (8.8, 2)):
        for i in range(count):
            z = -10.2+i*1.5
            loft([(z, x+pick.uniform(-.4, .4), -5, 2.7, 2.2), (z+1.25, x, -5, 2.7, 2.2)], gold, root, line=.3)


def balance(root, small):
    """An apothecary's beam. The loaded pan sinks."""
    brass = foil(*BRASS)
    thick = 1.05 if small else .85
    loft([(-22, 0, 0, 7.4, 4), (-20.6, 0, 0, 7.2, 4), (-19.6, 0, 0, 4.4, 3), (-18.4, 0, 0, 2.2, 2), (-17, 0, 0, 1.4, 1.4),
          (0, 0, 0, 1.05, 1.05), (8, 0, 0, 1.0, 1), (9.4, 0, 0, 1.9, 1.7), (10.6, 0, 0, 1.0, 1)], brass, root, line=.45)
    ball((0, 0, 13.4), (1.7, 1.7, 1.9), brass, root, line=.45)
    lean, reach = radians(12), 10.8
    arms = [Vector((s*reach*cos(lean), -.8, 11.6-s*reach*sin(lean))) for s in (-1, 1)]
    cord(curve([arms[0], Vector((-5, -.8, 13.8)), Vector((0, -.8, 11.6)), Vector((5, -.8, 11.6)), arms[1]], 8),
         lambda t: thick*(.75+.6*sin(pi*t)), brass, root, line=.45)
    wire = foil((.0, '#6b4a1e'), (.5, '#d0a04e'), (.9, '#fff0bd'))
    for top, drop in zip(arms, (14, 15.6)):
        ball(top, (1.1, 1.1, 1.1), brass, root, line=.35)
        for dx in (-5.2, 5.2):
            cord([top, (top.x+dx, 0, top.z-drop)], .34 if small else .27, wire, root, line=.25, n=8)
        z = top.z-drop
        loft([(z-3.2, top.x, 0, 1.8, 1.7), (z-2.6, top.x, 0, 3.8, 3), (z-1.2, top.x, 0, 5.6, 4), (z, top.x, 0, 6.4, 4.6),
              (z+.5, top.x, 0, 6.4, 4.6)], brass, root, line=.45)
    return arms[1].x, arms[1].z-15.6


def lawyer(small):
    key(3.7, (-1.1, -.85, .75), .22, .4)
    sun((1.3, .7, .6), 3.0, (1, .75, .42), 10)
    backdrop([(0, '#d9b777'), (.35, '#94784a'), (.7, '#4a4632'), (1, '#1d1d1c')], (19, 5), (46, 32))
    # Law reports, out of the light.
    pick, x = Random(11), -41.
    shelf = ink('#3a2015', .7)
    for base in (-1.5, 22):
        block(-42, .4, base-1.6, base, 30, 20, shelf, line=0, bevel=.2)
    while x < -3:
        w = pick.choice((3.6, 4.4, 5.2))*(1.25 if small else 1)
        h, colour = pick.uniform(14.5, 18.5), pick.choice(('#6d1f1c', '#7a4a22', '#29483a', '#2a3a4e', '#5a1a1c'))
        w = min(w, .4-x)
        block(x, x+w-.35, -1.5, -1.5+h, 34, 12, ink(colour, .55), line=.3, bevel=.6)
        for z in (.18, .8):
            block(x+.25, x+w-.6, -1.5+h*z, -1.5+h*z+.8, 33.7, .3, ink('#c79a4a', .5), line=0, bevel=0)
        x += w

    def lapels(m):
        dress(m, '4a4530', '5d573d', 'fdf3dc', 'b01d1a')

    sitter((-22, 0, 7.8), .57, .30, 'e0a47a', 'aaa498', classic.Features(1.1, 1.5, .4, smile=-.1, hairline=1.6), 2, age=True,
           broad=True, hairdo=1, brow='6f665c', body=lapels)
    # Only the near pan shows, hanging from a beam out of the picture.
    root = seat((21, -4, 0), 1.)
    pan(root, small)
    dollar((21, -13, -7.2), 13, small=small, tilt=14)


def dove(root, small):
    """Lifting off to the right: body on the climb, both wings thrown up, tail spread below."""
    white, shade = ink('#fffdf6', .8, glow=.10), ink('#9db0b8', .9)

    def quill(a, b, wide, mat, y, bend=0.):
        a, b = Vector(a), Vector(b)
        way = b-a
        side = Vector((-way.y, way.x)).normalized()
        edge = []
        for s, stations in ((-1, range(0, 11)), (1, range(10, -1, -1))):
            for i in stations:
                t = i/10
                breadth = wide*(.45+.75*t-.2*t*t) if t < .75 else wide*.9*max(0, 1-((t-.75)/.25)**2)**.5
                p = a+way*t+side*(s*breadth+bend*t*t)
                edge.append((p.x, p.y))
        plate(edge, y, .22, mat, root, 0, line=.14)

    def wing(shoulder, wrist, primaries, secondaries, mat, y, wide):
        # Flight feathers first, then two rows of coverts over their roots.
        joint, arm = Vector(wrist), Vector(wrist)-Vector(shoulder)
        for i, tip in enumerate(secondaries):
            root_ = Vector(shoulder)+arm*(.1+.8*i/len(secondaries))
            quill(root_, tip, wide, mat, y+.9-i*.12, -.3)
        for i, tip in enumerate(primaries):
            quill(joint, tip, wide, mat, y+.2-i*.12, .5)
        for i, tip in enumerate([*secondaries, *primaries]):
            t = min(1, .15+i/(len(secondaries)+1))
            base = Vector(shoulder)+arm*t
            quill(base, base.lerp(Vector(tip), .46), wide*.95, mat, y-1.3-i*.08)
        cord(curve([(shoulder[0], y-1.6, shoulder[1]), ((shoulder[0]+wrist[0])/2+.5, y-1.8, (shoulder[1]+wrist[1])/2),
                    (wrist[0]+.2, y-1.6, wrist[1]+.4)], 8), lambda t: 1.5-.7*t, mat, root, line=0)

    wing((2.6, 1), (5, 5.6), [(4.8, 14.8), (6.9, 14.6), (8.5, 13), (9.5, 10.8), (9.8, 8.4)],
         [(2.2, 12), (3.4, 13.8)], shade, 3, 1.05)
    lean = seat((0, 0, 0), 1, (0, -50, 0))
    lean.parent = root
    for i, a in enumerate((-20, 20, -10, 10, 0)):
        t = radians(180+a)
        points = [(-7+u*cos(t)-v*sin(t), -.3+u*sin(t)+v*cos(t)) for u, v in
                  ((0, -.6), (5, -1.2), (8.6, -1.5), (9.5, -.7), (9.5, .7), (8.6, 1.5), (5, 1.2), (0, .6))]
        plate(points, 1.6-i*.22, .2, shade if i < 2 else white, lean, 0, line=.14)
    body = loft([(-9, 0, -.2, .7, .5), (-6.5, 0, -.2, 1.7, 1.4), (-3, 0, -.3, 2.6, 2.5), (.6, 0, -.4, 3, 3.1), (3.4, 0, -.2, 2.7, 2.8),
                 (5.6, 0, .1, 2.0, 2.1), (7, 0, .3, 1.7, 1.75)], white, axis='x', line=0)
    skull = ball((8.2, 0, .1), (2.15, 1.7, 1.85), white, line=0)
    crop = ball((2.2, 0, -1.2), (3.4, 2.7, 2.6), white, line=0)
    fuse([body, skull, crop], .22, white, lean, line=.18, soften=5)
    beak = ink('#c98a4a', .5)
    loft([(9.7, 0, -.2, .62, .6), (10.6, 0, -.5, .45, .42), (11.7, 0, -1., .12, .12)], beak, lean, axis='x', line=.12)
    ball((8.8, -1.52, .5), (.42, .25, .42), ink('#1a1416', .3), lean, line=0)
    wing((.6, 1.4), (-.4, 6.8), [(-6.6, 11.6), (-5.4, 14.2), (-3.4, 16.1), (-1.1, 17.1), (1, 16.8)],
         [(-6, 2.2), (-7, 5), (-7.2, 8.4)], white, -3.4, 1.25)
    # The sprig hangs from the beak, clear of the breast.
    stem = [(7.9, -1, 8.4), (9, -1, 6.8), (8.8, -1, 4.6)]
    cord(curve(stem), .24, ink('#3b5a2a', .7), root, line=0)
    for x, z, a in ((9.9, 6.2, 35), (7.9, 5.3, -50), (9.4, 3.8, 60)):
        leafy = seat((x, -1.2, z), 1, (0, a, 0))
        leafy.parent = root
        ball((0, 0, 0), (1.5, .4, .62), ink('#4f7f3a', .6), leafy, line=.12)


def dagger(root):
    steel = ((-2.3, 6), (-2.1, -6), (0, -14.5), (0, 6)), ((2.3, 6), (2.1, -6), (0, -14.5), (0, 6))
    for half, colour in zip(steel, ('#f4f1e2', '#8d97a0')):
        plate(half, 0, .8, ink(colour, .35, glow=.4), root, 0, line=0)
    plate([(-2.3, 6), (-2.1, -6), (0, -14.5), (2.1, -6), (2.3, 6)], .3, .8, ink('#69737c'), root, 0, line=.6)
    brass = foil(*BRASS)
    cord(curve([(-6.4, 0, 5.2), (-4.4, 0, 6.6), (0, 0, 6.8), (4.4, 0, 6.6), (6.4, 0, 5.2)]), 1.15, brass, root, line=.45)
    for x in (-6.5, 6.5):
        ball((x, 0, 5), (1.5, 1.5, 1.5), brass, root, line=.45)
    loft([(7.4, 0, 0, 1.6, 1.6), (10.5, 0, 0, 2.0, 1.9), (14.2, 0, 0, 1.6, 1.6)], ink('#3a1c14', .45), root, line=.45)
    for z in (8.8, 10.8, 12.8):
        cord([(-1.9, -.6, z), (0, -2, z+.5), (1.9, -.6, z+1)], .28, ink('#d0a04e', .4), root, line=0)
    ball((0, 0, 15.8), (2.1, 2.1, 2.0), brass, root, line=.45)


def counsel(small):
    # Two heads back to back, close in and in profile, between the knife and the bird.
    key(3.6, (-.3, -1.2, .6), .6, .55)
    sun((-1.5, .35, .35), 2.6, (1, .45, .28), 10)
    sun((1.5, .35, .5), 2.8, (.62, .85, 1), 10)
    red = backdrop([(0, '#e2402a'), (.45, '#b32019'), (1, '#4d0f12')], (-28, 4), (46, 34), y=70)
    blue = backdrop([(0, '#c4dcdc'), (.42, '#93bcc6'), (.68, '#4f8297'), (1, '#2b4d68')], (3, 3), (36, 40), y=69)
    del red
    for v, x in zip(blue.data.vertices, (-1, 60, 60, -1)):
        v.co.x = x
    for way, x, y, flesh, locks, hat, band, coat, linen, build, beard, nose, drop, smile in (
            (-1, -9.4, 14, '#d2936c', '#2b1a13', '#a07446', '#d9c69c', '7a3a26', 'f7ead0', 1.2, .4, 1.02, 0, -.5),
            (1, 7.4, -14, '#dea07a', '#3b261b', '#2c4c78', '#a8b8bf', '222e4a', 'fff6e2', .4, .3, .98, .9, 1.8)):
        man = seat((x, y, -11.6-drop), .268, (0, way*3, 0))
        tab_profile.head(man, way, flesh, locks, hat, band, build=build, beard=beard, bow=way < 0, nose=nose, smile=smile)
        m = portrait.Model()
        profile_coat(m, coat, linen)
        m.vertices = [(-way*b, way*a, c) for a, b, c in m.vertices]
        body = m.place(x-way*4.2)
        body.scale, body.location.y, body.location.z = (.70,)*3, y, -20.2-drop
        tab_profile.grain(portrait.paint(coat), 1.3, .4, mottle=.14)
        rim(body, .12)
    dagger(seat((-31.5, 48, 2.5), 1.02, (0, 20, 0)))
    dove(seat((29.8, -75, -1.2), 1.), small)    # nearest the lens: nothing hides it


def printed(name, pixels):
    """Hand a typeset page (rows from the top) to a sheet of soft, slightly crumpled paper."""
    h, w = pixels.shape[:2]
    image = bpy.data.images.new(name, w, h)
    rgba = np.ones((h, w, 4), np.float32)
    rgba[..., :3] = pixels[::-1]
    image.pixels.foreach_set(rgba.ravel())
    image.pack()
    mat = ink('#fffbea', .92).copy()
    tree = mat.node_tree
    shader = tree.nodes['Principled BSDF']
    shader.inputs['Specular IOR Level'].default_value = .15
    picture, spot, noise, bump = (tree.nodes.new(n) for n in ('ShaderNodeTexImage', 'ShaderNodeTexCoord',
                                                              'ShaderNodeTexNoise', 'ShaderNodeBump'))
    picture.image = image
    noise.inputs['Scale'].default_value, noise.inputs['Detail'].default_value = .30, 2
    bump.inputs['Strength'].default_value, bump.inputs['Distance'].default_value = .55, 1.1
    link = tree.links.new
    link(spot.outputs['UV'], picture.inputs['Vector'])
    link(picture.outputs['Color'], shader.inputs['Base Color'])
    link(spot.outputs['Object'], noise.inputs['Vector'])
    link(noise.outputs['Fac'], bump.inputs['Height'])
    link(bump.outputs['Normal'], shader.inputs['Normal'])
    return mat


def leaf(root, w, h, mat, y, curl=3., crease=1.2, corner=0., roll=1.4, wave=0.):
    """One sheet: rolled over at the spine, creased across the middle, its free edge lifting."""
    nu, nv, points, uv = 60, 72, [], []
    for j in range(nv+1):
        v = j/nv
        for i in range(nu+1):
            u = i/nu
            x, z, d = (u-.5)*w, (.5-v)*h, 0.
            free = max(0, (u-.55)/.45)
            lift = curl*free**2.4*(.45+.75*v)
            d -= lift
            x -= .22*lift*free
            spine = max(0, (.10-u)/.10)
            d += roll*2.2*spine**2
            x += roll*.5*spine**2
            # the half fold: a soft ridge towards the reader
            d -= crease*max(0, 1-abs(v-.52)/.30)**1.4
            z += .35*sin(u*5+wave)*free+.22*sin(u*7+wave*2)*(v-.5)
            x += .28*sin(v*6+wave)*free
            tip = max(0, u+v-(2-corner))
            if corner and tip:
                d -= 5.5*tip**1.4*8
                x -= 7*tip**1.3*2
                z += 7*tip**1.3*2
            points.append((x, y+d, z))
            uv.append((u, 1-v))
    n = nu+1
    obj = mesh(points, [(j*n+i, j*n+i+1, (j+1)*n+i+1, (j+1)*n+i) for j in range(nv) for i in range(nu)], mat, root,
               smooth=True, line=0)
    layer = obj.data.uv_layers.new(name='Page')
    for loop in obj.data.loops:
        layer.data[loop.index].uv = uv[loop.vertex_index]
    return obj


def photograph():
    """Sit one of the lookouts for the press. Returns greyscale rows from the top."""
    import tempfile
    studio()
    key(2.6, (-.7, -1.1, .5), 1.3, 1.1)
    backdrop([(0, '#f0ece2'), (.6, '#b9b4a9'), (1, '#8b877e')], (0, 4), (26, 26))
    sitter((0, 0, 3), .62, .22, 'f0c4a0', '2a1a14', classic.Features(-.2, .8, .3, smile=-.3), 1, hat=('4a4a4c', '121214'),
           slant=-.05, age=True, beard=.6, body=lambda m: dress(m, '3c3c40', '55555a', 'fffaf0', '18181a'))
    scene = kit.scene
    scene.render.resolution_x, scene.render.resolution_y = 330, 320
    scene.camera.data.ortho_scale = 38
    with tempfile.TemporaryDirectory() as folder:
        scene.render.filepath = str(Path(folder)/'press.png')
        bpy.ops.render.render(write_still=True)
        shot = bpy.data.images.load(scene.render.filepath)
        rgba = np.empty(330*320*4, np.float32)
        shot.pixels.foreach_get(rgba)
        bpy.data.images.remove(shot)
    grey = rgba.reshape(320, 330, 4)[::-1, :, :3] @ np.array((.3, .59, .11))
    low, high = np.quantile(grey, (.02, .98))
    return np.clip((grey-low)/(high-low), 0, 1)*.92+.04


def gazette(small):
    """This morning's edition on a table: a front page over two more, soft and well thumbed."""
    photo = photograph()
    studio()
    key(4.1, (-1.25, -1, 1.0), .30, .50)
    desk = ink('#8a4f2b', .55)
    tab_profile.grain(desk, 3.4, .25, (1, 1, 9), .28)
    mesh([(-60, 34, -40), (60, 34, -40), (60, 34, 40), (-60, 34, 40)], [(0, 1, 2, 3)], desk, line=0)
    pages = [printed(f'Inside {seed}', news_page.inside(33, 44, seed, small)) for seed in (31, 77, 12)]
    under = seat((-17, 20, -4), 1, (0, 29, 0))
    for i in range(3):
        leaf(under, 33, 44, pages[i], 6-2.6*i, 2.4+.5*i, 1.0, wave=i*1.3)
    beside = seat((28, 22, -5), 1, (0, 19, 0))
    for i in range(3):
        leaf(beside, 31, 42, pages[2-i], 6-2.6*i, 2.2+.7*i, 1.0, wave=2+i)
    front = seat((5.6, 2, -3.2), 1, (0, -7, 0))
    # The later sections fan out behind the front page and curl by different amounts.
    for i in range(5):
        d = 5-i
        leaf(front, 36.5, 45.5, pages[i % 3], d*1.9, 5.6-.75*i, 1.2, wave=i*.9).location = (d*.95, 0, -d*.30)
    cover = printed('Front', news_page.front(36.5, 46, photo, small))
    leaf(front, 36.5, 46, cover, 0, 3.4, 2.0, corner=.34, wave=.4)


def stats(small):
    key(3.0, (-.75, -1, .95), .4, .55)
    backdrop([(0, '#fff8df'), (.4, '#f3deb0'), (.75, '#cda16c'), (1, '#7d5236')], (-12, 10), (62, 40), mottle=.04)
    rule = ink('#b89668', .9, glow=.7)
    step = 6.5 if small else 5
    for i in range(int(82/step)+1):
        block(-40+i*step-.22, -40+i*step+.22, -22, 24, 60, .1, rule, line=0, bevel=0)
    for i in range(int(46/step)+1):
        block(-42, 42, -20+i*step-.22, -20+i*step+.22, 60, .1, rule, line=0, bevel=0)
    # Lacquered columns on a walnut desk.
    table = seat((0, 0, -15.4), 1, (14, 0, 0))
    mesh([(-50, -40, 0), (50, -40, 0), (50, 24, 0), (-50, 24, 0)], [(0, 1, 2, 3)], ink('#5b2f1c', .35), table, line=0)
    spin = seat((0, 0, -15.4), 1, (12, 0, 0))
    lacquer = ink('#c0191b', .24)
    shader = lacquer.node_tree.nodes['Principled BSDF']
    shader.inputs['Coat Weight'].default_value = .6
    tops = []
    for i, h in enumerate((13.5, 9.5, 17, 21.5, 26.5)):
        x = -29+i*14.3
        one = seat((x, 0, 0), 1, (0, 0, 24))
        one.parent = spin
        w = 4.2
        points = [(sx*w, sy*w, z) for z in (0, h) for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        mesh(points, [(0, 1, 2, 3), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], lacquer, one,
             line=.5, bevel=.55)
        tops.append((x, h))
    path = [(-41, 5), (-29, 11.8), (-17, 2.6), (-6, 11), (2.5, 7), (13, 15), (19, 11.4), (31.5, 17.8)]
    cord([(x, 34, z) for x, z in path], 1.0 if small else .85, ink('#24405c', .4, glow=.2), line=.35, n=10)
    plate([(37, 20.4), (29.6, 20.2), (33.4, 14.2)], 32, 1.6, ink('#24405c', .4, glow=.2), None, .2, line=.35)
    for x, z in path[1:-1]:
        ball((x, 33, z), (1.55, 1.2, 1.55), foil(*GOLD), line=.4)


def city(small):
    """A street plan seen close and slantwise: four or five blocks of small roofs, each with a pale kerb, and dark lanes between."""
    key(3.4, (-1.0, -.55, .95), .45, .5)
    backdrop([(0, '#5a4038'), (.5, '#35252a'), (1, '#17131a')], (24, 18), (56, 36))
    tilt = seat((-6, 0, -17), 1, (52, 0, 0))
    spin = seat((0, 0, 0), 1, (0, 0, 31))
    spin.parent = tilt
    pick = Random(27)
    lane, kerb, yard = ink('#4a4446', .9), ink('#f4ead2', .8, glow=.1), ink('#35302c', .9)
    lawn = ink('#4c4a1e', .9)
    roofs = [ink(c, .75) for c in ('#8f8a80', '#b0a78f', '#6d6a68', '#77706a', '#94694c', '#c3b190', '#54687a')]
    pitch, lines = 19., 4
    leaf = pitch*2
    for i in range(3):
        # Folded leaves: alternate slopes catch the light differently.
        fold = seat(((i-1)*leaf, 0, .8 if i == 1 else 0), 1, (0, (-1.5, 2, -1.5)[i], 0))
        fold.parent = spin
        half, deep = leaf/2-.12, pitch*lines/2

        def slab(x0, x1, y0, y1, z0, z1, mat, line=0., bevel=0.):
            points = [(x, y, z) for z in (z0, z1) for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))]
            return mesh(points, [(0, 1, 2, 3), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], mat,
                        fold, line=line, bevel=bevel)
        slab(-half, half, -deep, deep, -1, 0, lane, line=0)
        for a in range(2):
            for b in range(lines):
                x, y = (a-.5)*pitch, (b-(lines-1)/2)*pitch
                s = pitch/2-(2.6 if small else 2.3)
                slab(x-s, x+s, y-s, y+s, 0, .5, kerb)
                s -= .95 if small else .7
                if (i*2+a, b) in ((3, 2), (1, 1), (4, 0)):
                    slab(x-s, x+s, y-s, y+s, .4, .7, lawn)
                    continue
                slab(x-s, x+s, y-s, y+s, .4, .6, yard)
                n = 3 if small else 4
                g = s/n
                for u in range(n):
                    for v in range(n):
                        cx, cy = x-s+(2*u+1)*g, y-s+(2*v+1)*g
                        slab(cx-g+.25, cx+g-.25, cy-g+.25, cy+g-.25, .5, pick.uniform(1.4, 3.8), pick.choice(roofs), line=.25, bevel=.15)


def safe(small):
    key(3.0, (-.85, -1, .9), .3, .45)
    sun((-1.2, -.3, .1), .8, (1, .8, .55), 16)
    backdrop([(0, '#f6dcaa'), (.35, '#d3a368'), (.75, '#8a5a38'), (1, '#4a2c20')], (30, 10), (56, 36))
    steel, dark = ink('#87949a', .38, .2), ink('#56656d', .42, .2)
    brass = foil(*BRASS)
    x0, x1, z0, z1 = -6, 31, -15.5, 16.5
    # Frame around the opening, then the box behind it.
    outer = [(x0-4, z0-4), (x1+4, z0-4), (x1+4, z1+3.4), (x0-4, z1+3.4)]
    inner = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    points = [(x, y, z) for y in (0, 5) for ring in (outer, inner) for x, z in ring]
    faces = [(i, (i+1) % 4, (i+1) % 4+4, i+4) for i in range(4)]
    faces += [(i+4, (i+1) % 4+4, (i+1) % 4+12, i+12) for i in range(4)]
    faces += [(i, (i+1) % 4, (i+1) % 4+8, i+8) for i in range(4)]
    mesh(points, faces, steel, line=.6, bevel=.7)
    rim_ = [(x0-.2, z0-.2), (x1+.2, z0-.2), (x1+.2, z1+.2), (x0-.2, z1+.2)]
    cord([(x, -.4, z) for x, z in rim_], .5, brass, closed=True, line=0, n=8)
    block(x0-1, x1+1, z0-1, z1+1, 20, 1, ink('#1a1512', .9), line=0, bevel=0)
    for a, b in (((x0, z0), (x0, z1)), ((x1, z1), (x1, z0)), ((x0, z1), (x1, z1)), ((x1, z0), (x0, z0))):
        mesh([(a[0], 5, a[1]), (b[0], 5, b[1]), (b[0], 20, b[1]), (a[0], 20, a[1])], [(0, 1, 2, 3)], ink('#2c221d', .8), line=0)
    block(x0, x1, 1.2, 2.6, 6, 14, ink('#7e8a8c', .4, .3), line=.35, bevel=.2)
    # Upper shelf: notes in paper bands. Lower shelf: bars.
    for i in range(4):
        for j in range(2 if i % 2 else 3):
            x, z = x0+3.4+i*8.6, 2.7+j*3
            block(x, x+7.4, z, z+2.7, 8, 6, ink('#2f7a42', .8, glow=.2), line=.4, bevel=.3)
            block(x+2.6, x+4.8, z-.02, z+2.75, 7.8, .3, ink('#f3e3b4', .8, glow=.2), line=0, bevel=0)
    for x, z in ((15.4, -15.4), (22.8, -15.4), (19.1, -11.2)):
        plate([(x, z), (x+7, z), (x+6.1, z+3.9), (x+.9, z+3.9)], 9, 5, foil(*GOLD), None, .3, line=.45)
    # Door on its left-hand hinge, swung towards us.
    door = seat((x0-4.4, -1, 0), 1, (0, 0, 0))
    leaf = seat((0, 0, 0), 1, (0, 0, 52))
    leaf.parent = door
    w = 34
    pts = [(x, y, z) for y in (-2.6, 2.6) for x, z in ((-w, z0-1), (0, z0-1), (0, z1+1), (-w, z1+1))]
    mesh(pts, [(0, 1, 2, 3), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], steel, leaf, line=.6,
         bevel=.8)
    block(-w+4, -4, z0+3, z1-3, -3.3, .8, dark, leaf, line=.35, bevel=.4)
    hub = seat((-w/2, -4.2, 3.4), 1)
    hub.parent = leaf
    turn = [(8.2*cos(t), 0, 6.6*sin(t)) for t in (i*pi/24 for i in range(48))]
    cord(turn, 1.35, brass, hub, closed=True, line=.45)
    for t in (pi/2, pi/2+2*pi/3, pi/2+4*pi/3):
        cord([(0, 0, 0), (7*cos(t), 0, 5.6*sin(t))], .95, brass, hub, line=0)
    ball((0, -1.2, 0), (3.1, 1.6, 2.6), brass, hub, line=.45)
    for z in (z0+4.4, z1-6.4):
        loft([(z, 0, 0, 1.9, 1.9), (z+4.6, 0, 0, 1.9, 1.9)], brass, seat((x0-3.6, -2.5, 0)), line=.45)
    # The deed, coming out into the light.
    page = seat((7.5, -30, -8.6), 1, (0, 27, 0))
    block(-10.5, 10.5, -10, 11, 0, .3, ink('#fffbea', .8, glow=.28), page, line=.5, bevel=0)
    rows(-8.4, 8.2, 8.6, 2.7 if small else 2.3, 4, -.25, '#6f6457', page, 3)
    block(-4.4, 4.4, 8.9, 10.1, -.25, .05, ink('#2b2520', .9, glow=.4), page, line=0, bevel=0)
    seal = [(5.2+1.9*cos(t), -4.4+1.9*sin(t)) for t in (i*pi/9 for i in range(18))]
    plate(seal, -.5, .4, ink('#c3201b', .4), page, .2, line=.3)
    tab_hand.build()


def help_mark(small, lit):
    """Black enamel in a silver edge. Pressed, the enamel lights up."""
    key(3.0, (-.8, -1, 1), .4, .8)
    s, cx, cz = (1.0, -1.4, 1.6) if not small else (.80, -1.2, 5.1)
    if lit:
        cz -= .7
    silver = foil(*GOLD) if lit else foil((.0, '#6f7475'), (.35, '#a9aca4'), (.6, '#e4e2d2'), (.85, '#fffdf0'))
    coat = ink('#fff0b8' if lit else '#14131a', .16, glow=.55 if lit else 0)
    keys = [(-9.4, 9.6), (-7.4, 14.6), (-2.6, 17.9), (3.6, 17.6), (8.8, 13.6), (9.6, 7.4), (6.4, 2.2), (1.6, -2.2),
            (-.4, -5.2), (-.6, -8.4)]
    path = curve([(cx+x*s, cz+z*s) for x, z in keys], 10)
    n = len(path)-1
    def width(extra):
        return [(5.2+1.0*sin(pi*min(1, i/n*1.1))+extra)*s for i in range(n+1)]
    foot = Vector((cx-.6*s, cz-15.8*s))
    def dot(r, y, depth, mat, line, bevel):
        plate([(foot.x+r*cos(t), foot.y+r*sin(t)) for t in (i*pi/18 for i in range(36))], y, depth, mat, None, bevel,
              line=line, segments=4)
    head, tail = path[0]-(path[1]-path[0]).normalized()*1.1*s, path[-1]+(path[-1]-path[-2]).normalized()*1.1*s
    cast([head, *path[1:-1], tail], width(2.6), 0, 3, 1., silver, None, line=.75)
    cast(path, width(-.2), -1.6, 3, 1.1, coat, None, line=0)
    dot(4.6*s, 0, 3, silver, .75, 1.)
    dot(3.2*s, -1.6, 3, coat, 0, 1.1)


TABS = (trio, audit, lawyer, counsel, gazette, stats, city, safe)


def shoot(path, size, scale):
    scene = kit.scene
    scene.render.resolution_x, scene.render.resolution_y = (v*UNIT for v in size)
    # The width sets the scale: ortho_scale measures the longer side.
    scene.camera.data.ortho_scale = max(size)*scale
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    remove_stamps(path)


def studio():
    kit.inks.clear()
    portrait.paint.cache_clear()
    kit.studio()
    kit.scene.cycles.samples = 40
    kit.scene.cycles.max_bounces = 4


def main(folder, names):
    folder.mkdir(parents=True, exist_ok=True)

    for build in TABS:
        for cut, size in FRAMES.items():
            if not names or build.__name__ in names:
                studio()
                build(cut == 'small')
                shoot(folder/f'tab-{build.__name__}-{cut}.png', size, FRAMES['large'][0]/size[0])
    for cut, size in HELP.items():
        for state in ('up', 'down'):
            if not names or 'help' in names:
                studio()
                help_mark(cut == 'small', state == 'down')
                shoot(folder/f'help-{state}-{cut}.png', size, 1)


if __name__ == '__main__':
    target, *subjects = sys.argv[sys.argv.index('--')+1:]
    main(Path(target).resolve(), subjects)
