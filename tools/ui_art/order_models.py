# SPDX-License-Identifier: GPL-3.0-or-later
"""Painted miniatures for the organiser's order rows and card keys.

Run in Blender 5.2: -P order_models.py -- STUDIO [subject ...]

The older interface used a small, full-colour painting for every order. These are new
scenes with the same subjects and the same close crops. One unit is one printed pixel
of the 800 book; an order's well is thirty units wide and centred on the origin. The
640 book is a second render: same staging, a relatively heavier keyline, fewer marks.
"""
from math import cos, pi, radians, sin
from pathlib import Path
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
if __name__ == '__main__':
    sys.modules['order_models'] = sys.modules[__name__]     # lieutenant.py shares our page size
import key_models as k
from key_models import ball, cord, curve, fuse, ink, loft, mesh, plate, seat
import order_plan as plan

SKIN, WHITE = '#dca273', '#f3ead2'
small, unit = False, 1.


# --- small parts -----------------------------------------------------------

def wide(line):
    """Keep a keyline just as visible on the compact page."""
    return line*unit


def at(x, y, z, scale=1., turn=(0, 0, 0), parent=None):
    root = seat((x, y, z), scale, turn)
    root.parent = parent
    return root


def box(x0, x1, z0, z1, y, colour, depth=1., bevel=.2, line=0., root=None, **kw):
    mat = colour if not isinstance(colour, str) else ink(colour, **kw)
    return plate([(x0, z0), (x1, z0), (x1, z1), (x0, z1)], y, depth, mat, root, bevel, line=wide(line))


def wall(colour, y=16, **kw):
    return box(-60, 60, -60, 60, y, colour, .5, 0, **kw)


def shape(points, y, colour, depth=.6, bevel=.12, line=0., root=None, **kw):
    mat = colour if not isinstance(colour, str) else ink(colour, **kw)
    return plate(points, y, depth, mat, root, bevel, line=wide(line))


def stroke(points, radius, colour, root=None, line=0., soft=0, **kw):
    mat = colour if not isinstance(colour, str) else ink(colour, **kw)
    if soft:
        points = curve(points, soft)
    return cord(points, radius, mat, root, line=wide(line))


def blob(where, size, colour, root=None, line=0., **kw):
    mat = colour if not isinstance(colour, str) else ink(colour, **kw)
    return ball(where, size if isinstance(size, tuple) else (size,)*3, mat, root, line=wide(line))


def halo(x, z, radius, colour, y=14, power=1., squash=1.):
    """A soft pool of light painted on the backdrop."""
    mat = bpy.data.materials.new('Halo')
    mat.use_nodes = True
    tree = mat.node_tree
    tree.nodes.clear()
    new, link = tree.nodes.new, tree.links.new
    geo, sub, size, length = new('ShaderNodeNewGeometry'), new('ShaderNodeVectorMath'), new('ShaderNodeVectorMath'), \
        new('ShaderNodeVectorMath')
    sub.operation, size.operation, length.operation = 'SUBTRACT', 'DIVIDE', 'LENGTH'
    sub.inputs[1].default_value = (x, y, z)
    size.inputs[1].default_value = (radius, 1e6, radius*squash)
    ramp, glow, clear, mix, out = (new(n) for n in ('ShaderNodeValToRGB', 'ShaderNodeEmission', 'ShaderNodeBsdfTransparent',
                                                    'ShaderNodeMixShader', 'ShaderNodeOutputMaterial'))
    ramp.color_ramp.interpolation = 'EASE'
    ramp.color_ramp.elements[0].color, ramp.color_ramp.elements[1].color = (power,)*3+(1,), (0, 0, 0, 1)
    glow.inputs['Color'].default_value = (*k.linear(colour), 1)
    link(geo.outputs['Position'], sub.inputs[0])
    link(sub.outputs[0], size.inputs[0])
    link(size.outputs[0], length.inputs[0])
    link(length.outputs['Value'], ramp.inputs['Fac'])
    link(ramp.outputs['Color'], mix.inputs['Fac'])
    link(clear.outputs[0], mix.inputs[1])
    link(glow.outputs[0], mix.inputs[2])
    link(mix.outputs[0], out.inputs['Surface'])
    r = radius
    obj = mesh([(x-r, y, z-r*squash), (x+r, y, z-r*squash), (x+r, y, z+r*squash), (x-r, y, z+r*squash)],
               [(0, 1, 2, 3)], mat, None, line=0)
    obj.visible_shadow = obj.visible_diffuse = False
    return obj


def lamp(where, power, colour='#ffd9a0', size=4.):
    data = bpy.data.lights.new('Lamp', 'POINT')
    data.energy, data.color, data.shadow_soft_size = power, k.linear(colour), size
    obj = bpy.data.objects.new('Lamp', data)
    obj.location = where
    k.coll.objects.link(obj)


def dim(key=1., fill=1., room=1.):
    """Set the three studio lights against each other for a night scene."""
    suns = [o for o in k.coll.objects if o.type == 'LIGHT']
    suns[0].data.energy *= key
    suns[1].data.energy *= fill
    k.scene.world.node_tree.nodes['Background'].inputs['Strength'].default_value *= room


def look(pitch):
    eye = k.scene.camera
    p = radians(pitch)
    eye.location, eye.rotation_euler = (0, -150*cos(p), 150*sin(p)), (pi/2-p, 0, 0)


def crop(zoom, x=0., z=0.):
    """Step closer: keep a detail large instead of showing all of its owner."""
    k.scene.camera.data.ortho_scale *= zoom
    k.scene.camera.location.x += x
    k.scene.camera.location.z += z


# --- people ----------------------------------------------------------------

def hair(root, colour, line=.4):
    mat = ink(colour, .55)
    loft([(.38, 0, .10, 1.06, 1.02), (.85, 0, .06, 1.03, 1.06), (1.22, 0, .08, .80, .88), (1.40, 0, .1, .4, .5)],
         mat, root, line=wide(line))
    ball((0, .42, .05), (1.06, .78, 1.02), mat, root, line=wide(line))


SCULPTED = 6.5      # a face this many printed pixels wide shows its features


def printed(root):
    """How wide the two units of a head print."""
    size, up = 2., root
    while up:
        size, up = size*up.scale.x, up.parent
    return size/unit


def face(top, skin, locks, gaze, wide_, look):
    """The sculpted head of lieutenant.py on the neck of a small bust."""
    from lieutenant import Look, head, tone
    small_ = 1.3 if wide_ < 10 else 1.15 if wide_ < 14 else 1.
    kept = dict(flesh=skin, lid=tone(skin, .84), hollow=tone(skin, .55), locks=locks or '#33221c', hair='parted' if locks else 'cropped',
                gaze=gaze, eyes=small_, brow=2.3*small_, glow=.14)
    head(at(0, 0, -1.47, .0278, (0, 0, 0), top), Look(**{**kept, **look}))


def person(where, scale, coat, shirt='#efe4c8', tie='#a32a1c', hat=None, tilt=(0, 0, 0), lift=.05, locks=None,
           skin=SKIN, turn=(6, 0, 0), eyes=True, nod=(0, 0, 0), body=True, parent=None, line=.42, look=None):
    """`look` casts a sculpted face (lieutenant.Look). One too small for that gets simple eyes."""
    root = at(*where, scale, turn, parent)
    flesh = ink(skin, .7, glow=.3)
    cloth = ink(coat, .8, glow=.12)
    if body:
        k.suit(root, cloth, shirt, tie, flesh, not small, wide(line))
    top = at(0, 0, 0, 1, nod, root)
    across = printed(root)
    if eyes and across >= SCULPTED:
        root['face'] = top
        face(top, skin, locks, max(-1.6, min(1.6, -.06*(turn[2]+nod[2]))), across, look or {})
    else:
        k.skull(top, flesh, eyes, wide(line))
        if locks:
            hair(top, locks)
    if hat:
        k.fedora(top, ink(hat[0], .8, glow=.08), ink(hat[1], .8), tilt, lift, wide(line))
    return root


def gape(root, x, y, z, size, colour):
    """An open mouth. On a sculpted face it goes between the lips, whichever way the head is thrown."""
    if root.get('face'):
        root, x, y, z = root['face'], 0, -1.20, -.86
    ball((x, y, z), size, ink(colour, .8), root, line=0)


def arm(root, points, coat, skin=SKIN, r=.62, tip=.46, cuff='#f3ead2', fist=.52, line=.42):
    """A sleeve through shoulder, elbow and wrist. The hand is a mitten at this size."""
    path = curve(points, 7)
    cord(path, lambda t: r+(tip-r)*t, ink(coat, .8, glow=.12), root, line=wide(line))
    end, way = path[-1], (path[-1]-path[-2]).normalized()
    if cuff:
        cord([end-way*.05, end+way*.22], tip*.92, ink(cuff, .8, glow=.2), root, line=0)
    if fist:
        flesh = ink(skin, .7, glow=.3)
        ball(end+way*(.2+fist*.8), (fist, fist, fist), flesh, root, line=wide(line*.8))
    return end+way*(.2+fist*.8)


def trouser(root, points, cloth, r=.8, tip=.6, line=.42):
    cord(curve(points, 7), lambda t: r+(tip-r)*t, ink(cloth, .8, glow=.1), root, line=wide(line))


def shoe(where, scale, turn, colour='#1d1a1c', parent=None, line=.4, shine=.3):
    """Toe along X, ankle above the origin. About six units long."""
    root = at(*where, scale, turn, parent)
    hide = ink(colour, shine)
    foot = loft([(-1.6, 0, .75, .75, .8), (-1.1, 0, .95, 1., 1.1), (0, 0, 1.0, 1.05, 1.15), (1.2, 0, .7, 1.1, .85),
                 (2.6, 0, .55, 1.2, .66), (3.8, 0, .5, 1.05, .56), (4.5, 0, .4, .6, .36)], hide, axis='x', square=.86,
                line=0)
    ankle = loft([(.8, -.55, 0, 1.0, .95), (2.1, -.6, 0, .95, .9)], hide, line=0)
    fuse([foot, ankle], .1, hide, root, line=wide(line))
    plate([(-1.7, -.35), (4.7, -.2), (4.8, .15), (-1.75, .15)], -1.25, 2.5, ink('#120f10', .6), root, .05, line=wide(line))
    plate([(-1.7, -.75), (-.2, -.75), (-.1, .0), (-1.7, .0)], -1.15, 2.3, ink('#120f10', .6), root, .05, line=wide(line))
    return root


def hand(where, scale, turn, skin=SKIN, curl=(.15, .15, .15, .15), thumb=(48, .25), spread=6., flip=1, sleeve=None,
         cuff='#f3ead2', reach=7., line=.36, parent=None, raised=False):
    """An articulated hand. Fingers point along X, the palm faces the viewer.

    curl folds each finger towards the viewer (0 flat, 1 a fist); flip=-1 puts the thumb below.
    """
    root = at(*where, scale, turn, parent)
    flesh = ink(skin, .62, glow=.22)
    palm = loft([(-1.55, 0, 0, .34, .50), (-1.1, 0, 0, .40, .62), (-.4, 0, 0, .48, .92), (.4, 0, 0, .46, 1.0),
                 (.95, .02, 0, .36, .96), (1.12, .04, 0, .22, .84)], flesh, axis='x', square=.8, line=0)
    base = ball((-.42, -.20, .52*flip), (.62, .40, .46), flesh, line=0)
    heel = ball((-.55, -.16, -.45*flip), (.60, .38, .44), flesh, line=0)
    fuse([palm, base, heel], .07, flesh, root, line=wide(line))
    # The raised palm reads at only two pixels per finger. Leave a
    # hairline between the fingers and taper the two outer ones more.
    fingers = ((.72, .92), (.245, 1.05), (-.235, 1.0), (-.69, .80))
    if raised:
        spread = 2.5
        fingers = ((.72, .91), (.24, 1.06), (-.24, .97), (-.72, .73))
    for i, (z, length) in enumerate(fingers):
        side = radians((1.5-i)*spread*flip)
        p, bend, joints = Vector((.80, .0, z*flip)), 0., []
        joints.append(p)
        for part, share in ((.74, 75), (.50, 95), (.40, 60)):
            bend += radians(share*curl[i])
            p = p+Vector((cos(bend)*cos(side), -sin(bend), cos(bend)*sin(side)))*part*length*1.08
            joints.append(p)
        radius = (.165, .19, .18, .145)[i] if raised else .215
        cord(curve(joints, 4), lambda t: radius+.06-.07*t*t, flesh, root, line=wide(line*.8))
        ball(joints[-1], (radius,)*3, flesh, root, line=wide(line*.8))
    out, fold = radians(thumb[0]), thumb[1]
    p, joints = Vector((-.55, -.22, .62*flip)), []
    joints.append(p)
    for part, share in ((.72, 0), (.66, 40), (.42, 45)):
        out -= radians(share*fold)
        p = p+Vector((cos(out), -.32*fold-.12, sin(out)*flip)).normalized()*part
        joints.append(p)
    cord(curve(joints, 4), lambda t: .33-.07*t, flesh, root, line=wide(line*.8))
    ball(joints[-1], (.265,)*3, flesh, root, line=wide(line*.8))
    if cuff:
        loft([(-2.15, 0, 0, .78, .88), (-1.35, 0, 0, .72, .82)], ink(cuff, .8, glow=.2), root, axis='x', square=.9,
             line=wide(line))
    if sleeve:
        loft([(-reach, 0, 0, 1.35, 1.6), (-2.6, 0, 0, .98, 1.12), (-1.8, 0, 0, .92, 1.04)], ink(sleeve, .8, glow=.1), root,
             axis='x', square=.9, line=wide(line))
    return root


def note(where, scale, turn, parent=None, tone='#b9c4a0', line=.35):
    """Our own banknote: a frame, a medallion and two corner seals."""
    root = at(*where, scale, turn, parent)
    pale, deep = ink(tone, .8, glow=.2), ink('#56694c', .8)
    plate([(-2.4, -1.05), (2.4, -1.05), (2.4, 1.05), (-2.4, 1.05)], 0, .06, pale, root, 0, line=wide(line))
    for x0, x1, z0, z1 in ((-2.15, 2.15, .72, .84), (-2.15, 2.15, -.84, -.72), (-2.15, -2.03, -.84, .84), (2.03, 2.15, -.84, .84)):
        plate([(x0, z0), (x1, z0), (x1, z1), (x0, z1)], -.05, .04, deep, root, 0, line=0)
    n = 24
    for r, y, mat in ((.62, -.07, deep), (.44, -.1, pale), (.24, -.13, deep)):
        plate([(r*.86*cos(2*pi*i/n), r*sin(2*pi*i/n)) for i in range(n)], y, .03, mat, root, 0, line=0)
    if not small:
        for x in (-1.45, 1.45):
            plate([(x+.3*cos(2*pi*i/12), .3*sin(2*pi*i/12)) for i in range(12)], -.07, .03, deep, root, 0, line=0)
    return root


def tommy(where, scale, turn, parent=None, line=.35):
    """Drum gun, muzzle along X."""
    root = at(*where, scale, turn, parent)
    steel, wood = ink('#2b3038', .3, .3), ink('#8a4f24', .5)
    box(-1.6, 1.5, -.35, .4, -.3, steel, .6, .08, line, root)
    cord([(1.4, 0, .1), (4.4, 0, .1)], .17, steel, root, line=wide(line))
    cord([(4.2, 0, .1), (4.8, 0, .1)], .27, steel, root, line=wide(line))
    n = 28
    plate([(.55+.95*cos(2*pi*i/n), -.85+.95*sin(2*pi*i/n)) for i in range(n)], -.36, .72, steel, root, .08, line=wide(line))
    plate([(-1.5, .3), (-4.2, -.1), (-4.3, -1.35), (-3.7, -1.35), (-1.6, -.3)], -.25, .5, wood, root, .08, line=wide(line))
    plate([(-1.0, -.3), (-.4, -.3), (-.6, -1.35), (-1.2, -1.35)], -.2, .4, wood, root, .06, line=wide(line))
    plate([(1.7, -.1), (3.2, -.1), (3.2, -.5), (1.7, -.5)], -.25, .5, wood, root, .06, line=wide(line))
    return root


def flame(x, y, z, height, width, lean=.2, strength=1.):
    for step, (grow, colour) in enumerate(((1., '#c8371a'), (.74, '#f0791c'), (.48, '#fbc64a'), (.24, '#fff0b8'))):
        h, w, dy, rings = height*(.35+.65*grow), width*grow, -.7*step, []
        for j in range(15):
            f = j/14
            sway = lean*h*f*f+.12*w*sin(7*f+x)
            rings.append((z+h*f, x+sway, y+dy, max(.03, w*(.35+.65*sin(pi*min(1, .22+f*.78)))*(1-f)**.55), .5))
        loft(rings, ink(colour, .8, glow=strength), None, line=0)


def badge(x, z, radius, plus):
    """A yellow counter, on whole pixels so that its sign prints clean."""
    n = 48
    ring = [(cos(2*pi*i/n), sin(2*pi*i/n)) for i in range(n)]
    plate([(x+radius*a, z+radius*b) for a, b in ring], -30, 1, ink('#fbe7a0', .5, glow=.35), None, .4, line=wide(.6))
    plate([(x+(radius-1)*a, z+(radius-1)*b) for a, b in ring], -30.4, .5, ink('#f0b83c', .5, glow=.35), None, .1, line=0)
    long, half = (3., 1.) if not small else (3.4, 1.35)
    red = ink('#a02414', .6, glow=.3)
    bar = [(-long, -half), (long, -half), (long, half), (-long, half)]
    if plus:
        bar = [(-half, long), (-half, half), (-long, half), (-long, -half), (-half, -half), (-half, -long), (half, -long),
               (half, -half), (long, -half), (long, half), (half, half), (half, long)]
    plate([(x+a, z+b) for a, b in bar], -31, .5, red, None, .1, line=0)


# --- business --------------------------------------------------------------

def deal():
    look(4)
    wall('#8c5a34')
    for x in (-13, -8.2, 8.2, 13):
        box(x-1, x+1, -6, 16, 14, '#6e4122', 2, .3)
    box(-30, 30, 11.5, 20, 13, '#a06c40', 3, .4)
    box(-6.6, 6.2, -9, 11.5, 13, '#a83420', 2, .5, .3)
    box(-4.2, 3.8, -2, 9.2, 12.6, '#7c2014', 1, .2)
    box(-3.6, 3.2, -1.4, 8.6, 12.2, '#a9cbd6', .6, .1, glow=.5)
    box(-2.0, 1.6, .8, 6.0, 11.6, WHITE, .4, .1, .2, glow=.3)
    if not small:
        for z in (4.8, 3.4, 2.0):
            box(-1.4, 1.0, z-.35, z+.3, 11.3, '#a34a2c', .3, 0)
    box(-40, 40, -30, -9, 9, '#d8bfa2', 2, .3, glow=.2)
    person((-11.6, 0, 6.0), 3.7, '#7c1f1c', hat=('#54201c', '#1d1416'), turn=(4, 0, 62), tilt=(-3, 0, 0))
    person((11.8, 0, 3.6), 3.7, '#46607c', tie='#23364e', locks='#21191a', turn=(4, 0, -62), skin='#c98a5c')
    flesh = ink(SKIN, .7, glow=.3)
    arm(None, [(-11.5, -4.5, -2.6), (-8, -7, -7.2), (-2.2, -8, -7.6)], '#8a2521', r=2.2, tip=1.6, fist=0, line=.42)
    arm(None, [(12, -4.5, -5), (8.4, -7, -8.8), (2.6, -8, -7.8)], '#4c6884', r=2.2, tip=1.6, fist=0, line=.42)
    # two right hands: four fingers wrap over, one thumb lies on top
    ball((-.7, -8, -7.4), (2.2, 1.6, 1.7), flesh, line=wide(.35))
    other = ink('#c98a5c', .7, glow=.3)
    ball((1.4, -8.2, -7.6), (1.9, 1.5, 1.6), other, line=wide(.35))
    for i in range(3 if small else 4):
        z = -6.6-i*(.95 if small else .75)
        stroke([(1.6, -9.6, z), (.2, -10, z-.1), (-1.4, -9.6, z-.2)], .46, other, line=.25)
    stroke([(-2, -9.4, -6.2), (-.4, -9.9, -5.7), (1.2, -9.4, -5.8)], .55, flesh, line=.25)


def setup():
    look(7)
    wall('#7b4a2c')
    for i in range(7):
        box(-20, 20, 16-i*4.6-.25, 16-i*4.6+.25, 15.4, '#5f361f', 1, 0)
    # arched shop window with the new owner in front of it
    arch = [(-13, -7), (-4.2, -7), (-4.2, 7)]+[(-8.6+4.4*cos(t), 7+5.2*sin(t)) for t in (pi*i/10 for i in range(11))]+[(-13, 7)]
    shape(arch, 12, '#e2b877', 2, .3, .3)
    shape([(-8.6+(x+8.6)*.8, (z-1)*.86+1) for x, z in arch], 11.6, '#a9cbd6', .5, .1, glow=.45)
    box(-40, 40, -30, -11, 14, '#cbbba2', 2, .3)
    box(.2, 8.4, -11, 11, 13, '#1f1a1e', 2, .1)
    box(-.8, .4, -11, 12, 12, '#b07a44', 2, .2, .2)
    box(-.8, 9.4, 11, 12.4, 12, '#b07a44', 2, .2, .2)
    # the red door stands open, with a blue pane
    door = at(8.6, 11, 0, 1, (0, 0, -52))
    box(0, 9.4, -11.6, 11, 0, '#b8281a', 1, .3, .35, door)
    box(1.8, 7.6, 0, 9, -.4, '#7d1a12', .5, .1, 0, door)
    box(2.4, 7.0, .6, 8.4, -.7, '#7f9fb2', .4, .1, 0, door, glow=.25)
    box(2.0, 7.4, -9.6, -2, -.4, '#8f1d13', .5, .2, 0, door)
    boss = person((-9.6, 2, 5.2), 2.15, '#8f2320', hat=('#7c1c18', '#2a1416'), turn=(4, 0, 20), tie='#23364e')
    for s in (-1, 1):
        trouser(boss, [(s*.75, 0, -5), (s*.8, 0, -7.4)], '#4a1916', .95, .8)
    for x, z, w in ((-4.4, -10.8, 5), (-4.0, -6.6, 4.2)):
        box(x-w/2, x+w/2, z, z+4.2, -3, '#d9a93e', 4, .3, .35)
        box(x-.4, x+.4, z, z+4.2, -3.3, '#8a5a1e', .4, .1)
    person((2.6, -2, 5.6), 2.0, '#b99a78', hat=('#7a5a3c', '#3a2418'), turn=(4, 0, 72), eyes=False)
    for pts, y in (([(0, 0, -5), (1.4, 0, -7.2), (2.6, 0, -8.6)], .6), ([(0, 0, -5), (-.8, 0, -7.2), (-2.6, 0, -8.2)], -.4)):
        path = [(2.6+2*x, -2+y, 5.6+2*z) for x, _, z in pts]
        stroke(path, lambda t: 1.6-.4*t, '#8d7458', line=.4, soft=6)
        shoe((path[-1][0], -2+y, path[-1][2]-.7), .55, (0, 0, 0), '#3a2015')
    box(4.6, 10.4, -3.4, 2.4, -6, '#c98a3c', 5, .3, .4)
    for z in (-1.4, .6):
        box(4.6, 10.4, z-.2, z+.2, -6.3, '#8a5524', .4, 0)
    stroke([(2.2, -5, 1.4), (3.4, -7, -3.2), (6.4, -7.4, -3.6)], lambda t: 1.35-.4*t, '#c4a684', line=.4, soft=6)
    blob((7.2, -7.4, -3.4), 1.0, SKIN, line=.3)


def books():
    look(8)
    wall('#a86a36')
    box(-30, 30, 2.6, 4.2, 9, '#6b3d1e', 6, .3, .3)
    box(-30, 30, 14.4, 20, 9, '#6b3d1e', 6, .3)
    for x, tone in ((-12, '#c04a1e'), (-5.6, '#d8661e'), (1.0, '#b23c1a'), (13, '#c04a1e')):
        loft([(4.4, x, 9, 2.2, 2.2), (5, x, 9, 2.6, 2.4), (9.6, x, 9, 2.6, 2.4), (10.8, x, 9, 1.7, 1.6)], ink(tone, .18), None,
             line=wide(.35))
        loft([(10.8, x, 9, 1.9, 1.8), (12.4, x, 9, 1.9, 1.8)], ink('#e8d3a0', .3), None, line=wide(.35))
        box(x-1.6, x+1.6, 6, 8.6, 6.2, WHITE, .5, .1, glow=.2)
    # a till and stock on the counter
    box(-16, -2.2, -13, -3.6, -1, '#d98a34', 6, .5, .4)
    box(-15, -3.2, -7.2, -4.8, -1.6, '#f0cf7a', 1, .3, .2)
    if not small:
        for x in (-13, -10.4, -7.8, -5.2):
            blob((x, -2.2, -9.4), .75, '#f6e3a8', line=.2)
            blob((x, -2.2, -11.6), .75, '#f6e3a8', line=.2)
    for x in (-13.4, -9.4, -5.4):
        loft([(-3.6, x, 2, 1.5, 1.5), (-.6, x, 2, 1.5, 1.5), (.2, x, 2, .8, .8), (1.4, x, 2, .8, .8)], ink('#f2dfb0', .3), None,
             line=wide(.3))
    box(-40, 40, -30, -11.5, -2, '#6e3c1c', 8, .5, .3)
    suit = '#2c5686'
    person((6.0, 0, 6.0), 4.0, suit, hat=('#2a5f92', '#152338'), tie='#1c2c48', turn=(10, 0, -12), nod=(10, 0, 0))
    arm(None, [(13.8, -2, -4), (14.4, -6, -9), (9.4, -9, -9.6)], '#33608f', r=2.3, tip=1.7, fist=1.7)
    arm(None, [(-1.8, -2, -4), (-2.4, -6, -8.6), (3.0, -9, -9.8)], '#33608f', r=2.3, tip=1.7, fist=1.7)
    book = at(6, -9, -11.4, 1, (-62, 0, 0))
    box(-6, 6, -3.2, 3.2, .4, '#7c1f1c', .6, .2, .3, book)
    for s in (-1, 1):
        box(min(0, s*5.6), max(0, s*5.6), -2.9, 2.9, 0, WHITE, .5, .2, .15, book, glow=.25)
    stroke([(9.6, -11, -9.6), (12.4, -12, -4.6)], .5, '#e8b43c', line=.3)


def collect():
    wall('#8e1b17')
    halo(4, 4, 20, '#c03020', 15.9, .8)
    navy = '#25466e'
    person((-8.2, 4, 7.4), 4.6, navy, hat=('#2f6480', '#142234'), tie='#1b2a44', turn=(6, 0, 24), tilt=(4, -6, 0), lift=-.05)
    # his open hand waits below; the payer's fist brings the notes down to it
    for j, tilt in enumerate((58, 47, 36)):
        note((.8+j*.6, -4+j*.8, -3.2-j*.4), 3.1, (0, -tilt, 0))
    hand((7.2, -9, 6.4), 3.6, (0, 128, 0), curl=(.42, .46, .5, .55), thumb=(38, .7), sleeve='#3a2a22', flip=1, reach=8)
    hand((-5.6, -10, -9.4), 3.7, (0, -38, 0), curl=(.36, .34, .34, .36), thumb=(52, .5), sleeve=navy, reach=8, flip=1)


def money(badges=False):
    wall('#23402f')
    halo(8, 8, 18, '#3f6a4a', 15.9, .8)
    dx = -2.2 if badges else 0
    flesh = ink(SKIN, .62, glow=.22)
    # fingers behind, a fan of notes, the thumb pressed on top
    for i, (x, z) in enumerate(((-9.6, -4.4), (-8.4, -7.8), (-6.4, -10.8), (-3.6, -13.0))):
        stroke([(x+6+dx, 3, z+3.4), (x+2+dx, .4, z+.6), (x+dx, -2.6, z), (x+.8+dx, -4.2, z+1.6)], lambda t: 1.75-.35*t, flesh,
               line=.4, soft=6)
    for j, (tilt, x, z, tone) in enumerate(((66, -8.4, 3.6, '#a9b795'), (52, -5.6, 5.0, '#b9c4a0'), (38, -2.6, 5.6, '#cbd3b0'))):
        note((x+dx, 1-j*1.6, z), 4.6, (0, tilt, 0), tone=tone)
    if badges:
        lumps = [((4, -3, -5), (5, 3, 3.4), 38), ((9, -2, -10), (7, 4, 5.4), 40)]
    else:
        lumps = [((5, -3, -3.4), (6, 3.2, 4.0), 38), ((11.5, -2, -9.4), (8, 4.4, 7.4), 40)]
    parts = []
    for where, size, tilt in lumps:
        part = ball(where, size, flesh, line=0)
        part.rotation_euler.y = radians(tilt)
        part.location = Vector(where)-part.rotation_euler.to_matrix() @ Vector(where)
        parts.append(part)
    parts.append(cord(curve([(9+dx, -4, -5), (3+dx, -5.4, -.6), (-3.6+dx, -5.6, 3.6)], 8), lambda t: 3.4-1.3*t, flesh, line=0))
    parts.append(ball((-3.8+dx, -5.6, 3.7), (2.1, 1.9, 2.1), flesh, line=0))
    fuse(parts, .3, flesh, None, line=wide(.45), soften=8)
    ball((0, 0, 0), (1.5, .5, 1.05), ink('#f0c8a0', .3, glow=.3), at(-3.9+dx, -7.4, 4.1, 1, (0, 36, 0)), line=wide(.15))
    if badges:
        badge(8.5 if not small else 8.4, 8.5 if not small else 8.4, 5.5, True)
        badge(8.5 if not small else 8.4, -8.5 if not small else -8.4, 5.5, False)


def rate():
    money(True)


def bribe():
    money()


def ship():
    look(5)
    crop(.94, .3, .4)
    wall('#8ec4d4', glow=.4)
    halo(0, 16, 22, '#4f86b8', 15.9, .9, .6)
    for x, w, h, tone in ((-13, 5, 7, '#8a6a54'), (-8, 4, 10, '#7c5a48'), (-3.6, 4, 6, '#97765c'), (8, 5, 8.5, '#8a5f48'),
                          (12.6, 4.5, 11, '#755243'), (4, 4, 5, '#a07e62')):
        box(x-w/2, x+w/2, -2, h, 13, tone, 2, .1)
        if not small:
            for wx in (-1, 1):
                for wz in range(1, int(h)-1, 2):
                    box(x+wx-.35, x+wx+.35, wz, wz+.8, 12.8, '#e0c48a', .3, 0, glow=.3)
    box(-40, 40, -40, -1.4, 10, '#2f6088', 1, 0)
    boat = at(-.6, 0, -1, 1, (0, 1.5, -14))
    steel, deck = ink('#5e666c', .55), ink('#c9c2ac', .7)
    # hull rings along X, sharp at the bow
    hull = []
    for x, half, keel, top in ((-12.6, 1.6, -3.4, 2.6), (-11.6, 2.8, -5.4, 2.4), (-6, 3.6, -6.2, 1.8), (3, 3.6, -6.2, 2.0),
                               (8.4, 2.6, -6.0, 3.0), (11.6, 1.0, -5.4, 4.2), (13.4, .15, -3.0, 5.0)):
        hull.append((x, 0, (keel+top)/2, half, (top-keel)/2))
    loft(hull, steel, boat, axis='x', square=.55, line=wide(.45))
    loft([(x, c, z-(r-1.25)*.98-.05, w*1.03, 1.25) for x, c, z, w, r in hull[1:-1]], ink('#a82a1c', .5), boat, axis='x', square=.6,
         line=0)
    box(-7.6, 3.4, 1.8, 5.2, -2.6, deck, 5, .2, .35, boat)
    box(-5.6, 1.4, 5.2, 8.0, -2.1, deck, 4, .2, .35, boat)
    if not small:
        for x in (-6, -3.6, -1.2, 1.2):
            box(x-.55, x+.55, 3, 4.2, -2.9, '#3b4650', .3, 0, 0, boat)
    for x in (-3.8, -.2):
        loft([(8, x, 0, 1.15, 1.15), (12.6, x-.3, 0, 1.15, 1.15)], ink('#2a2c30', .5), boat, line=wide(.35))
        loft([(9.8, x-.12, 0, 1.22, 1.22), (11.0, x-.2, 0, 1.22, 1.22)], ink('#b8301e', .5), boat, line=0)
    stroke([(7.6, 0, 2.6), (7.6, 0, 10.6)], .3, '#4a3626', boat, .2)
    stroke([(7.6, 0, 10), (12.6, 0, 5)], .14, '#4a3626', boat)
    # sea: a dark trough, then foam along the hull
    for z, tone, y in ((-6.4, '#234f78', -6), (-10.4, '#2f6594', -8), (-14, '#1e466c', -10)):
        pts = [(-20+i, z+.7*sin(i*1.05+z)) for i in range(41)]
        shape(pts+[(20, -30), (-20, -30)], y, tone, 1, .1)
    for x, z, w in ((9.8, -5.8, 3.4), (4.6, -6.5, 3), (-1.6, -6.7, 2.6), (-8.4, -6.4, 3)):
        blob((x, -7, z), (w, 1, .72), '#eef4ee', glow=.5)
    for x, z, w in ((-10, -10.6, 2.6), (7, -11, 3)):
        blob((x, -9.4, z), (w, .6, .35), '#8fb8cc', glow=.4)


def donate():
    wall('#17356c')
    crop(.90, .4, -.6)
    halo(3, 0, 19, '#2f62ae', 15.9, .9)
    # a white bowl passes from one pair of hands to another
    hand((-9.6, 2, 3.0), 4.3, (0, 14, 0), curl=(.18, .2, .2, .22), thumb=(-6, .2), sleeve='#2c2b34', reach=8, flip=1)
    rows = []
    for r, z in ((2.6, -5.4), (3.0, -5.2), (6.2, -2.4), (8.4, 1.6), (8.8, 2.2), (8.2, 2.2), (6.0, -1.6), (1.0, -4.2)):
        rows.append((z, 0, 0, r, r))
    bowl = at(.6, -4, -.4, 1, (24, 10, 0))
    loft(rows, ink('#eef0ea', .35, glow=.15), bowl, line=wide(.45))
    for x, y, z in ((-3.4, 0, 1.0), (0, -2, 1.2), (3.2, .6, 1.0), (.4, 2.6, 1.4), (-2, 3, 1.2)):
        blob((x, y, z), (2.1, 2.1, .7), '#e6ae38', bowl, .25, rough=.3, metal=.3)
    hand((8.8, -11, -9.0), 4.4, (0, 146, 0), curl=(.2, .22, .24, .26), thumb=(62, .35), sleeve='#6b2a20', reach=8, flip=-1)


# --- movement --------------------------------------------------------------

def guard():
    wall('#2a1c12')
    box(-11, 12, -30, 13.4, 14, '#6e4a26', 1, .3, .3)
    box(-9, 10, -30, 11.6, 13.2, '#3b2716', 1, .2)
    box(-8, 9, -30, 10.4, 12.6, '#efe0b0', 1, .1, glow=.5)
    for x in (-3.4, 4.4):
        box(x-.6, x+.6, -30, 11, 12.2, '#4a301a', .6, .1)
    box(-9, 10, 1.4, 2.6, 12.2, '#4a301a', .6, .1)
    coat = '#1e4c5c'
    person((1.8, 0, 7.6), 3.9, coat, hat=('#23546e', '#10202c'), tie='#1a2030', turn=(6, 0, -10), tilt=(6, 0, 0), lift=-.04)
    gun = at(-1.4, -8.5, -2.4, 1, (0, 58, 0))
    steel, wood = ink('#59626a', .25, .4), ink('#a4602a', .4)
    stroke([(-15, 0, .2), (3, 0, .2)], .62, steel, gun, .4)
    stroke([(-9, -.1, -.7), (3, -.1, -.7)], .5, wood, gun, .3)
    plate([(2.6, 1.0), (12.6, -1.6), (12.8, -5.0), (10.6, -5), (4.6, -1.6), (2.4, -1.4)], -.8, 1.6, wood, gun, .3, line=wide(.4))
    arm(None, [(-6, -1, -2.2), (-9.2, -5, -5.4), (-5.2, -9.6, 2.0)], '#235768', r=2.2, tip=1.6, fist=1.75)
    arm(None, [(9.4, -1, -2.2), (10.6, -6, -10), (2.8, -10, -8.6)], '#235768', r=2.3, tip=1.7, fist=1.8)


def patrol():
    # the plan is a relief of blocks; the beat runs in yellow between them
    wall('#1d3a72')
    pitch = 9.
    for i in range(-1, 4):
        for j in range(-1, 4):
            x, z = -14+i*pitch, 12.6-j*pitch
            box(x-3.3, x+3.3, z-3.3, z+3.3, 12, '#7fa6d2', 3, .3)
            box(x-2.4, x+2.4, z-2.4, z+2.4, 11.6, '#27488a', .6, .1)
            if not small:
                box(x-1.1, x+(1.1 if (i+j) % 2 else .2), z-1.1, z+1.1, 11.2, '#5f8ac0', .6, .1)
    s = pitch/2
    route = [(-30, 12.6-s), (-14+s, 12.6-s), (-14+s, 30), (-14+s, 12.6-s+.01), (-14+s+pitch, 12.6-s), (-14+s+pitch, 12.6-s-pitch),
             (-14+s+2*pitch, 12.6-s-pitch), (-14+s+2*pitch, 12.6-s-2*pitch-1.6), (-30, 12.6-s-2*pitch-1.6)]
    gold = ink('#f6d862', .5, glow=.5)
    for (x0, z0), (x1, z1) in zip(route, route[1:]):
        w = .72*unit
        box(min(x0, x1)-w, max(x0, x1)+w, min(z0, z1)-w, max(z0, z1)+w, 9.6, gold, 1, .1)
    foot = shoe((-9.6, -6, -11.4), 3.3, (0, -5, 0), '#22242a', line=.5, shine=.22)
    if not small:
        for x in (.0, .75, 1.5):
            cord([(x, -1.05, 1.6-.28*x), (x+.36, -.3, 2.05-.3*x)], .1, ink('#c9c9c4', .4), foot, line=0)
    leg = at(-13.2, -6, -5.4, 1, (0, -16, 0))
    loft([(0, 0, 0, 5.0, 4.4), (16, .6, 0, 5.8, 5)], ink('#8b8580', .8), leg, line=wide(.5), square=.9)


def explore():
    wall('#8f8424')
    halo(0, 13, 20, '#c0b03c', 15.9, .8, .6)
    # a street map unfolded in four leaves: alternate folds catch the light
    xs, tops = (-13, -6.6, 0, 6.6, 13), (8.6, 10.6, 12.2, 10.6, 8.6)
    ys = (4, -1, 4, -1, 4)
    for i in range(4):
        pts = [(xs[i], ys[i], -20), (xs[i+1], ys[i+1], -20), (xs[i+1], ys[i+1], tops[i+1]-(1.3 if i % 2 == 0 else 0)),
               (xs[i], ys[i], tops[i]-(1.3 if i % 2 else 0))]
        back = [(x, y+.4, z) for x, y, z in pts]
        mesh(pts+back, [(0, 1, 2, 3), (7, 6, 5, 4), (0, 3, 7, 4), (1, 5, 6, 2), (3, 2, 6, 7), (0, 4, 5, 1)],
             ink('#f6e6c4', .8, glow=.22), None, line=wide(.4))

    def depth(x):
        for i in range(4):
            if x <= xs[i+1]:
                t = (x-xs[i])/(xs[i+1]-xs[i])
                return ys[i]+(ys[i+1]-ys[i])*t-.35
        return 4

    def track(points, r, colour):
        out = []
        for p, q in zip(points, points[1:]):
            out += [(p[0]+(q[0]-p[0])*t/12, 0, p[1]+(q[1]-p[1])*t/12) for t in range(12)]
        out.append((points[-1][0], 0, points[-1][1]))
        cord([(x, depth(x), z) for x, _, z in out], r, ink(colour, .8, glow=.2), None, line=0)
    r = .3*unit
    track([(-12, 4), (12, 4.8)], r, '#c9a98a')
    track([(-12, -3), (12, -2.2)], r, '#c9a98a')
    track([(-3.4, -14), (-3.0, 10)], r, '#c9a98a')
    track([(4.0, -14), (4.6, 10)], r, '#c9a98a')
    track([(-12, 1.4), (-7, .6), (-2, 1.6), (3, -6), (12, -7.6)], .62*unit, '#7fa6c0')
    track([(-9.6, -10), (-3.2, -8.4), (-3.2, 4.4), (4.4, 4.7), (8.6, 7.6)], .42*unit, '#c02c1a')
    for s in (-1, 1):
        # Pinch the outer leaf from behind. Only the thumb lies across the route side.
        stroke([(s*12, 4, -19), (s*12, 4, -10)], 3.3, '#243348', line=.4)
        stroke([(s*12, 4, -11), (s*12, 4, -9)], 2.9, WHITE, line=.35)
        blob((s*12, 4, -6), (3.5, 2.4, 4.1), SKIN, line=.4)
        stroke([(s*14, 3, -7), (s*13, 1, -5), (s*10, -.1, -3)], 1.55, SKIN, line=.4, soft=6)
        blob((s*10, -.1, -3), 1.55, SKIN, line=.36)


def recruit():
    look(3)
    wall('#a2957e')
    box(-40, 40, 10.6, 12, 15, '#867a66', 1, .2)
    for x in (-9, 9):
        box(x-.3, x+.3, 12, 20, 15.6, '#867a66', 1, 0)
    halo(0, 6, 16, '#cfc3a6', 15.4, .7)
    box(-40, 40, -30, -13.4, 14, '#d8ccb4', 1, 0)
    for x, y, z, s, coat, felt, band, turn, legs, skin in (
            (-10.2, 4, 7.0, 2.15, '#8d8b84', '#75736e', '#2c2a2c', 14, '#55534f', SKIN),
            (10.2, 4, 7.4, 2.15, '#c0862e', '#7c4a24', '#2c1a12', -14, '#4a3018', SKIN),
            (0, -3, 8.2, 2.4, '#8e1f1e', '#8a1d1c', '#210f10', 0, '#5a1414', SKIN)):
        root = person((x, y, z), s, coat, hat=(felt, band), turn=(4, 0, turn), skin=skin, lift=0)
        for side in (-1, 1):
            trouser(root, [(side*.8, 0, -5), (side*1.05, 0, -10)], legs, 1.1, .85)
            arm(root, [(side*2.35, 0, -2.5), (side*3.0, -.1, -4.2), (side*2.6, -.5, -5.8)], coat, r=.72, tip=.55, fist=.5)


def walk():
    look(6)
    wall('#4a2616')
    for x in (-10, 0, 10):
        box(x-.3, x+.3, 0, 30, 15.6, '#331a10', 1, 0)
    box(-40, 40, -40, -3, 13, '#a59c90', 2, 0)
    for x in (-11, 7):
        shape([(x, -3), (x+.8, -3), (x-3.2, -20), (x-4.4, -20)], 12.6, '#857c72', .4, 0)
    olive = '#54562a'
    # back leg pushing off, front leg striding to the right
    stroke([(-1.4, 2, 4), (-3.6, 2, -2), (-7.0, 3, -6.6)], lambda t: 3.4-.9*t, olive, line=.45, soft=8)
    shoe((-8.4, 3, -9.4), 1.55, (0, 38, 0), '#6b3417', line=.45)
    stroke([(1.6, .6, 6), (3.6, 0, -4), (5.0, -1, -9.4)], lambda t: 3.6-.9*t, '#686a34', line=.45, soft=8)
    shoe((5.6, -1, -13.0), 1.65, (0, -4, 0), '#7c3e1b', line=.45)
    tan, deep = ink('#c88a4a', .8, glow=.1), ink('#8f5a2c', .8)
    loft([(-3.4, .4, 0, 7.2, 4.2), (-2.8, .4, 0, 7.4, 4.4), (4, -.2, 0, 5.9, 4), (12, -.4, 0, 5.2, 3.8), (24, -.4, 0, 6, 4)],
                 tan, None, line=wide(.5), square=.86)
    shape([(1.2, 20), (2.4, 20), (4.4, -3.2), (2.6, -3.2)], -4.8, deep, .7, .1)
    # Wrap the strap around the waist, inside the swinging arms.
    loft([(z, -.4, 0, 5.7, 4.4) for z in (9, 11.2)], ink('#603419', .7), line=wide(.3), square=.86)
    box(.1, 3.9, 8.6, 11.6, -5.6, '#e0b45c', .6, .2, .3)
    box(1, 3, 9.5, 10.7, -6, '#603419', .3, .1)
    arm(None, [(-7.4, -1, 20), (-8.4, -2, 13), (-6.6, -3, 6)], '#d2965a', r=2.4, tip=1.8, fist=1.9)
    arm(None, [(7.0, 0, 20), (9.0, -1, 13), (9.6, -3, 7)], '#b87c40', r=2.4, tip=1.8, fist=1.9)


# --- pressure --------------------------------------------------------------

def warn():
    """Intimidate: a big man cracks his knuckles, cropped at the chest."""
    wall('#241d14')
    crop(.80, -.3, -3.0)
    coat = ink('#3a3126', .8, glow=.06)
    loft([(-22, 0, 6, 17, 6), (0, 0, 6, 17.5, 6.4), (12, 0, 6, 16.4, 6), (17, 0, 6, 8, 4)], coat, None, line=0, square=.8)
    shape([(-5.6, 20), (5.6, 20), (3.6, -20), (-3.6, -20)], -2, '#efe6cc', 1, .1, .3, glow=.2)
    shape([(-1.5, 20), (1.5, 20), (2.2, -4), (0, -7), (-2.2, -4)], -3, '#7e1c18', 1, .3, .3)
    for s in (-1, 1):
        shape([(s*4.6, 20), (s*13, 20), (s*13.4, 9), (s*9.6, 8), (s*11, 5), (s*2.6, -14), (s*3.6, -2)], -4, coat, 1, .3, .45)
    # the fist, and the other hand squeezing it
    sleeve = '#4a3f30'
    arm(None, [(-20, -2, -4), (-15, -7, -11), (-7.0, -10, -9.4)], sleeve, r=4.4, tip=3.2, cuff=None, fist=0, line=.5)
    arm(None, [(20, -2, -4), (15.4, -7, -11), (8.4, -10, -9.0)], sleeve, r=4.4, tip=3.2, cuff=None, fist=0, line=.5)
    loft([(-8.8, -10, -9.2, 3.1, 3.3), (-6.6, -10, -9.2, 3.0, 3.2)], ink(WHITE, .8, glow=.2), None, axis='x', line=wide(.35))
    loft([(6.8, -10, -8.8, 3.0, 3.2), (9.0, -10, -8.8, 3.1, 3.3)], ink(WHITE, .8, glow=.2), None, axis='x', line=wide(.35))
    flesh, lit = ink('#cf9360', .62, glow=.2), ink('#e2ab78', .62, glow=.22)
    fuse([ball((3.2, -11, -8.4), (4.6, 3.2, 4.2), flesh, line=0), ball((6, -10, -8.8), (2.8, 2.6, 3), flesh, line=0)], .3, flesh, None,
         line=wide(.45))
    fuse([ball((-3.6, -12, -8.8), (3.8, 3, 3.8), lit, line=0), ball((-6, -10.6, -9.2), (2.6, 2.6, 3), lit, line=0)], .3, lit, None,
         line=wide(.45))
    for i in range(4):
        z = -5.6-i*2.05
        stroke([(-2.6, -14, z), (.6, -15.2, z+.3), (3.4, -14.2, z+.5)], lambda t: 1.18-.16*t, lit, line=.38, soft=6)
    stroke([(-4.6, -13.4, -5.4), (-2.2, -14.4, -3.4), (1.2, -14, -3.0)], lambda t: 1.45-.25*t, lit, line=.38, soft=6)
    if not small:
        blob((-.2, -16.2, -7.4), (1.0, .7, 1.0), '#e8b43c', line=.25, rough=.25, metal=.4)


def extort():
    wall('#8e1b17')
    halo(-4, 8, 18, '#b8301f', 15.9, .8)
    brown = '#a8622c'
    victim = person((-1.4, 3, 8.4), 3.9, brown, hat=None, locks='#5a3018', turn=(-8, 10, -8), tie='#e6dcc0', nod=(-14, 8, 0), skin='#e2ab78')
    gape(victim, 0, -1.02, -.78, (.32, .12, .26), '#4a1410')
    arm(None, [(-9.6, 3, .4), (-13, 0, -4), (-15.4, -2, -10)], brown, r=2.4, tip=1.8, fist=2)
    arm(None, [(6.6, 3, .8), (12, 0, .6), (12.6, -3, 6.2)], brown, r=2.4, tip=1.8, fist=2.0)
    blue = '#2f66a4'
    # the collector's sleeve comes up from the corner; his fist is full of shirt
    cord(curve([(17, -6, -19), (13.6, -7, -11.4), (3.6, -9, -2.6)], 9), lambda t: 5.2-1.9*t, ink(blue, .8, glow=.12), None, line=wide(.5))
    cord(curve([(4.6, -9, -3.5), (2.6, -9.4, -1.8)], 4), 3.0, ink(WHITE, .8, glow=.2), None, line=wide(.35))
    hand((.8, -10, -.2), 3.1, (0, 221, 0), curl=(.8, .82, .84, .86), thumb=(30, .8), cuff=None, flip=1, skin='#d29663')
    cord(curve([(-6, -8, -22), (-5, -9, -16)], 6), 4.2, ink('#28588f', .8, glow=.12), None, line=wide(.5))
    hand((-4.6, -11, -11.2), 3.5, (0, -86, 0), curl=(1., 1., 1., 1.), thumb=(20, 1.), cuff=WHITE, flip=-1, skin='#d29663')
    for x, y, z, a in ((-11.6, -4, 10.6, 24), (-12, -6, 2.4, -38), (9.8, -2, 11.6, -30), (11.8, -8, -6, 62), (-13, -8, -8.6, 70)):
        note((x, y, z), 1.05 if not small else 1.2, (0, a, 0), line=.3, tone='#dfe3c4')


def raid():
    look(3)
    wall('#19130f')
    halo(9, -4, 17, '#c6b03e', 15.9, 1.)
    # the door gives way: hinge stile on the left, the leaf swinging inwards
    box(-3.6, 1.4, -30, 30, 8, '#d9ceb4', 3, .3, .4, glow=.1)
    box(1.4, 3.0, -30, 30, 9, '#c0692a', 2.4, .2, .3)
    leaf = at(5.4, 6, 0, 1, (0, 7, -34))
    box(0, 14, -30, 19, 0, '#a0963a', 1.2, .3, .45, leaf, glow=.12)
    for z0, z1 in ((4, 14.6), (-13, 1)):
        box(2.4, 11.4, z0, z1, -.4, '#67601f', .5, .2, 0, leaf)
        box(3.4, 10.4, z0+1, z1-1, -.8, '#c0b54c', .5, .3, 0, leaf, glow=.12)
    for x, z, a in ((4.6, 3.2, 30), (6.4, -9.4, -20), (3.8, -3.0, 70), (8.6, 1.4, -50)):
        bit = at(x, -4, z, 1, (0, a, 0))
        shape([(-1.6, -.3), (1.8, 0), (-1.2, .5)], 0, '#e8c884', .4, 0, .25, bit)
    cloth = ink('#767a7e', .8, glow=.1)
    stroke([(-22, 2, -21), (-14.4, 1, -9), (-11, 0, -4)], lambda t: 6.4-1.4*t, '#5d6166', line=.5, soft=8)
    fuse([cord(curve([(-16, -2, -8), (-10.4, -3, -.8), (-4.8, -4, 3.6)], 8), lambda t: 4.8-.9*t, cloth, line=0),
          ball((-4.6, -4, 3.4), (3.9, 3.7, 3.9), cloth, line=0),
          cord(curve([(-4.4, -4, 3.4), (.4, -5, -1.2), (4.2, -5, -5.2)], 8), lambda t: 3.7-.9*t, cloth, line=0)], .3, cloth, None,
         line=wide(.5), soften=6)
    stroke([(3.4, -5, -4.4), (5.0, -5, -6.2)], 2.3, WHITE, line=.3)
    shoe((6.6, -5, -6.6), 1.85, (0, -42, 0), '#7a3e1c', line=.5)
    tommy((-5.0, -9, 10.6), 2.5, (0, -4, 0), line=.4)
    for x, z in ((-7.4, 8.0), (1.8, 9.4)):
        hand((x, -11.4, z), 2.5, (0, 90, 0), curl=(.9, .9, .9, .9), thumb=(40, .8), cuff=None, flip=1, skin='#dea56e')
    arm(None, [(-20, -8, 8), (-15, -9.5, 4.4), (-8.6, -11, 6.6)], '#83878b', r=3.4, tip=2.3, fist=0)
    arm(None, [(-16, -6, 19), (-6, -8, 18), (1.4, -11.2, 14.6)], '#8b8f93', r=3.4, tip=2.3, fist=0)


def captive():
    look(14)
    crop(1.02, 0, -2.2)
    wall('#1c1310')
    halo(0, -8.5, 17, '#c9b48c', 12, .95, .42)
    halo(0, 4, 15, '#6a4a2c', 15.9, .8)
    mesh([(-40, -40, -14), (40, -40, -14), (40, 12, -14), (-40, 12, -14)], [(0, 1, 2, 3)], ink('#8a7050', .9), None, line=0)
    dim(.45, .6, .5)
    data = bpy.data.lights.new('Spot', 'SPOT')
    data.energy, data.spot_size, data.spot_blend, data.shadow_soft_size = 260000, radians(44), .6, 1.5
    data.color = (1, .92, .74)
    spot = bpy.data.objects.new('Spot', data)
    spot.location = (-6, -14, 34)
    spot.rotation_euler = (Vector((-6, -14, 34))-Vector((0, -1, -9))).to_track_quat('Z', 'Y').to_euler()
    k.coll.objects.link(spot)
    wood = '#7c4322'
    for x in (-4.4, 4.4):
        box(x-.7, x+.7, -14, 7.4, 3.6, wood, 1.4, .2, .35)
        box(x-.7, x+.7, -14, -5, -5, wood, 1.4, .2, .35)
    box(-5, 5, 5.2, 8, 3.4, wood, 1.4, .3, .35)
    box(-5.4, 5.4, -5.6, -4.4, -5.4, wood, 10, .3, .35)
    root = person((0, 0, 6.2), 2.5, '#eee6d0', shirt='#eee6d0', tie='#eee6d0', locks='#6a3c1c', turn=(8, 0, 0), eyes=False, nod=(16, 4, 0))
    ball((0, -.75, -.02), (.92, .36, .24), ink('#a32a1c', .8, glow=.2), root, line=wide(.2))
    for s in (-1, 1):
        arm(root, [(s*2.2, 0, -2.4), (s*3.0, .5, -4.0), (s*2.0, 1.4, -5.0)], '#eee6d0', r=.75, tip=.6, fist=0)
        stroke([(s*1.6, -1, -5.6), (s*3.6, -7, -4.6), (s*4.4, -7.4, -5.8), (s*4.2, -6.4, -12.2)], lambda t: 1.9-.6*t, '#3f6076', line=.42,
               soft=7)
        shoe((s*4.2, -6.8, -13.4), .85, (0, 0, -90+s*18), '#4a2414', line=.35)
    for z in ((-2.5, -3.4, -4.3) if not small else (-2.7, -4.1)):
        path = [(2.72*cos(2*pi*i/36), .1+1.35*sin(2*pi*i/36), z) for i in range(36)]
        cord(path, .17*(1.3 if small else 1), ink('#c08a44', .8), root, closed=True, line=wide(.22))


# --- violence --------------------------------------------------------------

def smash():
    wall('#dfeaec', y=6, glow=.35)
    crop(.86, .4, .2)
    # a star-shaped hole through the pane, with the night behind it
    n, hole = 22, []
    for i in range(n):
        a = 2*pi*i/n+.12
        r = (13.6, 8.0, 11.2, 7.2)[i % 4]*(1+.14*sin(i*2.3))
        hole.append((-.4+r*cos(a), .6+r*.92*sin(a)))
    shape(hole, 4.6, '#1b3560', .6, 0, .45, glow=.15)
    for i in range(0, n, 2):
        a = 2*pi*i/n+.12
        x, z = hole[i]
        stroke([(x, 4.4, z), (x+7*cos(a+.12), 4.4, z+7*sin(a+.12)), (x+20*cos(a), 4.4, z+20*sin(a))], .2*unit, '#8fb0c2')
        if i % 4 == 0:
            stroke([(x+3*cos(a), 4.3, z+3*sin(a)), (x+4*cos(a+.5), 4.3, z+4*sin(a+.5))], .16*unit, '#8fb0c2')
    wood, pale = ink('#c98434', .45), ink('#e2ab58', .45)
    # a dining chair, back first
    chair = at(.6, -5, .2, 1.18, (14, 38, 62))
    for x in (-3.2, 3.2):
        cord([(x, 2.4, -8.6), (x, 2.8, 9.4)], .72, wood, chair, line=wide(.45))
        cord([(x, -3.8, -8.6), (x, -3.8, -.4)], .72, wood, chair, line=wide(.45))
    k.plate([(-4.0, -.6), (4.0, -.6), (4.0, .8), (-4.0, .8)], -4.6, 8.2, pale, chair, .3, line=wide(.45))
    for z in (4.0, 6.4, 8.8):
        k.plate([(-3.6, z-.7), (3.6, z-.7), (3.6, z+.7), (-3.6, z+.7)], 2.2, .8, pale, chair, .2, line=wide(.4))
    for y in (-3.8, 2.4):
        cord([(-3.2, y, -5.4), (3.2, y, -5.4)], .4, wood, chair, line=wide(.35))
    glass = ink('#f4fafa', .15, glow=.5)
    for x, y, z, s, a in ((-10.6, -9, -9.4, 2.1, 20), (10.8, -8, 9.8, 1.9, 130), (-9.8, -8, 9.4, 1.5, 70), (3.6, -9, -12, 1.7, 200),
                          (11.8, -9, -7.4, 1.6, 310)):
        k.plate([(-.9, -.6), (1.3, -.2), (.1, 1.2)], 0, .15, glass, at(x, y, z, s, (0, a, 0)), 0, line=wide(.35))


def punch():
    look(3)
    wall('#8a5a3c')
    for i in range(9):
        z = 16-i*3.6
        box(-40, 40, z-.2, z+.2, 15.7, '#6a4028', .5, 0)
        if not small:
            for x in range(-20, 21, 6):
                box(x+(i % 2)*3-.2, x+(i % 2)*3+.2, z-3.6, z, 15.7, '#6a4028', .5, 0)
    # one man holds him from behind, the other sinks a fist into the white shirt
    person((10.4, 5, 7.4), 3.7, '#70757c', hat=('#565a60', '#242428'), turn=(6, 0, -42), tie='#2a2c34')
    victim = person((1.2, 1, 6.6), 3.5, '#f1e9d6', shirt='#f1e9d6', tie='#a8301e', locks='#c08a2e', turn=(14, -10, -14), nod=(6, -8, 0),
                    skin='#e2ab78')
    gape(victim, .05, -1.04, -.80, (.34, .12, .24), '#4a1410')
    stroke([(13, -2, -1), (10, -6, 2.2), (4.6, -5, 1.4)], lambda t: 2.6-.8*t, '#7c8188', line=.42, soft=7)
    blob((3.6, -5.6, 1.2), 1.7, SKIN, line=.35)
    stroke([(3.4, 1, -15), (2.6, 1, -7)], 4.4, '#5a4128', line=.4)
    person((-9.6, -3, 5.4), 3.9, '#7c1f1c', hat=('#3c1614', '#160c0c'), turn=(6, 8, 58), tilt=(4, 0, 0), eyes=False)
    cord(curve([(-11.6, -8, -3.8), (-7.4, -11, -10.0), (.6, -10, -5.4)], 8), lambda t: 3.6-1.3*t, ink('#8e2623', .8, glow=.12), None,
         line=wide(.5))
    hand((1.8, -10.4, -4.6), 2.2, (0, -28, 0), curl=(1., 1., 1., 1.), thumb=(20, 1.), flip=1, skin='#dca273')
    star = [((3.0 if i % 2 else 5.2)*cos(pi*i/7), (3.0 if i % 2 else 5.2)*sin(pi*i/7)) for i in range(14)]
    shape([(5.6+x*.8, -3.6+z*.8) for x, z in star], -7.6, '#f6c93e', .4, 0, .3, glow=.5)


def torch():
    dim(.42, .8, .5)
    wall('#0e0b10')
    front = at(0, 6, 0, 1, (0, 3, 16))
    box(-22, 22, -30, 15.4, 0, '#6a3626', 3, .2, 0, front)
    for z in (15, 5.2, -5.0):
        box(-22, 22, z-.7, z+.7, -1, '#9a6044', 2, .2, .25, front)
    if not small:
        for i in range(12):
            box(-22, 22, 13.4-i*2.6-.12, 13.4-i*2.6+.12, -.15, '#532a1e', .3, 0, 0, front)
    for z0, z1, lit in ((7.0, 13.2, (0, 0, 1)), (-3.6, 3.4, (1, 1, 1)), (-15, -6.6, (1, 1, 0))):
        for x, on in zip((-10.6, -2.2, 6.8), lit):
            box(x-2.7, x+2.7, z0-.4, z1+.5, -.7, '#3a1f18', 1, .1, .2, front)
            box(x-2.0, x+2.0, z0, z1, -.9, '#f08a24' if on else '#1b1c26', .6, 0, 0, front, glow=.8 if on else .1)
            box(x-.25, x+.25, z0, z1, -1.2, '#3a1f18', .4, 0, 0, front)
            box(x-2, x+2, (z0+z1)/2-.25, (z0+z1)/2+.25, -1.2, '#3a1f18', .4, 0, 0, front)
    flame(6.2, -4, -14, 22, 5.0, .10)
    flame(1.2, -5, -15, 12, 3.4, -.12)
    flame(11.0, -5, -15, 13, 3.4, .12)
    flame(-10.8, 0, -3.4, 10, 2.5, .16)
    lamp((5, -12, -4), 9000, '#ff9a3c', 3)
    lamp((-10, -6, 2), 2200, '#ff9a3c', 2)
    halo(6, 4, 19, '#d8501c', 5.0, .42)


def bomb():
    wall('#12285c')
    halo(5, 7, 21, '#2f66c4', 15.9, 1.)
    ball((-5.0, 0, -6.0), (12.0,)*3, ink('#1c1e24', .2), line=wide(.5))
    neck = at(-5, 0, -6, 1, (0, 40, 0))
    loft([(11.0, 0, 0, 3.4, 3.4), (14.2, 0, 0, 3.4, 3.4)], ink('#33363e', .3), neck, line=wide(.45))
    stroke([(4.6, 0, 5.4), (6.0, 0, 7.6), (5.6, -1, 9.0), (6.6, -1, 10.0)], .62, '#c9a06a', line=.35, soft=6)
    cx, cz = 6.6, 10.4
    halo(cx, cz, 8.5, '#ffb648', -2.6, .85)
    for r, y, tone, n, twist in ((5.4, -3, '#f07a1c', 9, .1), (3.7, -3.4, '#fbd050', 8, .3), (1.9, -3.8, '#fffbe8', 8, 0)):
        pts = []
        for i in range(2*n):
            q = r if i % 2 == 0 else r*.45
            pts.append((cx+q*cos(pi*i/n+twist), cz+q*sin(pi*i/n+twist)))
        shape(pts, y, tone, .3, 0, glow=1.)
    # stencilled across the belly, on whole pixels
    white = ink('#f6f1e2', .7, glow=.95)
    t = 1.0 if not small else 1.3

    def bar(x0, x1, z0, z1):
        plate([(x0, z0), (x1, z0), (x1, z1), (x0, z1)], -13.5, .3, white, None, 0, line=0)
    for x in (-12, 1):
        bar(x-3, x+3, -5-2*t+.0, -5)
        bar(x-t, x+t, -12, -5)
    bar(-8, -8+2*t, -12, -5)
    bar(-2-2*t, -2, -12, -5)
    shape([(-8, -5), (-8+2*t+.2, -5), (-2, -12), (-2-2*t-.2, -12)], -13.5, white, .3, 0)


def hit():
    # A single target in the sights. Leave the face clear between the four marks.
    wall('#b19a60')
    halo(0, 2, 18, '#ffdf93', 15.9, .9)
    person((0, 0, 3.6), 4.25, '#202938', hat=('#343138', '#14141a'), tie='#811910',
           turn=(7, 0, -15), tilt=(5, 0, 4))
    sight = ink('#db2114', .65, glow=.55)
    ring = [(10.6*cos(pi*i/32), -10, 10.6*sin(pi*i/32)) for i in range(65)]
    stroke(ring, .78*unit, sight, line=.35)
    for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        stroke([(dx*r, -10, dz*r) for r in (7, 16)], .9*unit, sight, line=.35)


def ambush():
    look(6)
    dim(.62, 1.2, .8)
    wall('#16233f')
    halo(-2, 8, 18, '#3d6a8c', 15.9, .7)
    box(-40, 40, -40, -8, 13, '#23304a', 1, 0)
    # the target: a teal saloon caught broadside
    car = at(1.4, 5, 1.6, 1, (0, 0, -8))
    teal, trim = ink('#2f7a7e', .35), ink('#8fc0c0', .3)
    shape([(-13, -7), (13, -7), (13, .6), (6.4, 1.4), (4.6, 9), (-8.6, 9), (-10.4, 1.6), (-13, .6)], -3, teal, 8, .8, .45, car)
    shape([(-9.4, 8.4), (5.4, 8.4), (5.8, 10), (-9.6, 10)], -3.6, trim, 9, .4, .35, car)
    for x0, x1 in ((-8.4, -2.8), (-1.6, 4.0)):
        box(x0, x1, 1.6, 7.6, -3.5, '#cfe4ea', .5, .2, .25, car, glow=.4)
    box(-13.4, 13.4, -7.6, -6.2, -3.8, trim, 1, .2, .25, car)
    for x in (-8.4, 8.4):
        loft([(0, 0, 0, 3.6, 3.6), (2.4, 0, 0, 3.6, 3.6)], ink('#15161c', .6), at(x, -5.6, -7.4, 1, (-90, 0, 0), car), line=wide(.4))
        loft([(2.3, 0, 0, 1.6, 1.6), (2.8, 0, 0, 1.6, 1.6)], trim, at(x, -5.6, -7.4, 1, (90, 0, 0), car), line=0)
    # one gunman turned from us, one across the bonnet with a drum gun
    person((-9.4, -6, 1.4), 3.6, '#5e5c2c', hat=('#5c241c', '#1c1010'), turn=(8, 0, 142), tilt=(2, 0, 0), eyes=False)
    arm(None, [(-4.6, -8, -6), (-2.6, -11, -9), (-1.4, -11, -4.0)], '#6b6932', r=2.5, tip=1.7, fist=1.5)
    person((10.8, -5, .6), 3.6, '#2a4a7c', hat=('#24406a', '#0e1626'), turn=(8, 0, -58), tilt=(4, 0, 0), eyes=False)
    tommy((3.4, -12, -1.6), 1.75, (0, 228, 0), line=.4).scale = (1.75, 1.75, -1.75)
    arm(None, [(8.6, -9, -7), (6.4, -13, -8.4), (4.6, -13.4, -4.2)], '#335690', r=2.5, tip=1.7, fist=1.5)
    star = [((1.8 if i % 2 else 4.4)*cos(pi*i/6), (1.8 if i % 2 else 4.4)*sin(pi*i/6)) for i in range(12)]
    shape([(-3.0+x*.85, 5.6+z*.85) for x, z in star], -13, '#f59a24', .3, 0, glow=1.)
    shape([(-3.0+x*.45, 5.6+z*.45) for x, z in star], -13.4, '#fff2b0', .3, 0, glow=1.)


# --- staff card ------------------------------------------------------------

def drawer():
    look(24)
    crop(.88, -1.8, .4)
    wall('#7c1713', y=26)
    halo(-10, 8, 18, '#a3261c', 25.9, .7)
    case = at(3.6, 4, -2, 1.12, (0, 0, -40))
    steel, face, dark = ink('#a7a596', .5), ink('#c6c3b2', .5), ink('#3a382f', .7)
    box(-7, 7, -18, 14.4, 2, steel, 15, .4, .45, case)
    for z0, z1 in ((7.2, 13.4), (-18, -5.8)):
        box(-6.2, 6.2, z0, z1, 1.2, face, 1, .3, .35, case)
        box(-2.6, 2.6, (z0+z1)/2-.2, (z0+z1)/2+1.2, .4, '#5d5b4f', 1, .2, .2, case)
    box(-6.2, 6.2, -5, 6.2, 1.4, dark, 1, .1, 0, case)
    # the open drawer: front, sides, and one yellow folder lifted out of the row
    box(-6.2, 6.2, -5, 6.0, -12, face, 1.2, .3, .45, case)
    box(-2.8, 2.8, -.4, 1.4, -12.8, '#5d5b4f', 1, .2, .25, case)
    box(-2.4, 2.4, 2.4, 4.4, -12.4, WHITE, .5, .1, .2, case, glow=.2)
    for x in (-6, 5.2):
        box(x, x+.8, -5, 5.2, -11, steel, 12, .1, .3, case)
    for j in range(5):
        box(-5, 5, -4, 5.4, -9.4+j*2.4, '#d9cda6' if j % 2 else '#b8ab82', .5, .1, .25, case)
    folder = at(1, -5.4, 4.0, 1, (-6, -14, 0), case)
    shape([(-5.6, 0), (5.6, 0), (5.6, 7.6), (1.0, 7.6), (.2, 9.2), (-4.4, 9.2), (-5.6, 7.6)], 0, '#e8bc2e', .7, .15, .45, folder, glow=.12)
    shape([(-5.2, .4), (5.2, .4), (5.2, 8.4), (-5.2, 8.4)], .9, WHITE, .4, .1, .2, folder, glow=.2)


def ladder_rail(top, foot, half0, half1, rail, rungs, line=.55):
    wood, light = ink('#a9683a', .5), ink('#d9a066', .5)
    for i, z in enumerate(rungs):
        half = half0+(half1-half0)*(top-z)/(top-foot)
        cord([(-half, 1.5, z), (half, 1.5, z)], .72+.62*(top-z)/(top-foot), light, line=wide(line))
    for s in (-1, 1):
        plate([(s*half0-rail*.36, top), (s*half0+rail*.36, top), (s*half1+rail*.62, foot), (s*half1-rail*.62, foot)], -1, 3, wood, None, .5,
              line=wide(line))


def promote():
    """The same ladder and enamel arrow as the approved key, seen from its foot."""
    wall('#c9b592')
    halo(0, -14, 24, '#e0c8a0', 15.9, 1.)
    halo(0, 13, 24, '#a59a80', 15.8, .7, .7)
    ladder_rail(17, -18, 3.4, 12.0, 2.9, (13, 6.2, -2.4, -11.8) if not small else (12.4, 4.2, -5.4, -13.4))
    w, head, tip, neck, foot = (2.0, 5.4, 13.5, 6.0, -9.0) if not small else (2.4, 6.4, 13.6, 5.0, -9.4)
    shaft = plate([(-w, foot), (w, foot), (w, neck), (head, neck), (0, tip), (-head, neck), (-w, neck)], -6, 2.4,
                  ink('#d0281a', .36, glow=.12), None, .75, segments=1, line=wide(.7))
    shaft.visible_shadow = True


def transfer():
    wall('#c9b490')
    red = ink('#a02018', .5)
    box(-15.4, 15.4, -13, 13, 4, red, 2, .8, .5)
    page = '#f5ecd2'
    for s in (-1, 1):
        for j in range(2):
            leaf = at(s*.9, 2-j*1.2, 0, 1, (0, 0, s*(7-3*j)))
            box(min(0, s*12.8), max(0, s*12.8), -11.2+j*.4, 11.2-j*.4, 0, page, .5, .2, .3, leaf, glow=.22)
    # ring spine
    box(-.9, .9, -12.4, 12.4, -1, '#7c1712', 1.4, .3, .35)
    for z in ((9.4, 5.6, -5.6, -9.4) if not small else (9, -9)):
        stroke([(-1.9, -2, z), (0, -3.6, z+.2), (1.9, -2, z)], .55, '#e8b43c', line=.3, soft=5)
    # a face card on each page
    for s, coat, felt, tone in ((-1, '#3f6480', '#2c4a64', '#b4cbd4'), (1, '#b07426', '#7a4a22', '#e2c88c')):
        box(s*8-3.6, s*8+3.6, 1.8, 9.6, -2, tone, .4, .1, .35, glow=.15)
        person((s*8, -3.4, 6.2), 1.45, coat, hat=(felt, '#1c1414'), turn=(4, 0, -s*14), eyes=not small, line=.3)
        box(s*8-4.4, s*8+4.4, -3, 1.7, -5.4, page, .6, 0, 0, glow=.22)
    ink_red = ink('#c8281a', .36, glow=.12)
    if small:
        pts = [(-11.6, -5.0), (-5.4, .2), (-5.4, -2.6), (10.4, -2.6), (10.4, -7.4), (-5.4, -7.4), (-5.4, -10.2)]
    else:
        # an arched band, thick in the middle, ending in a broad head
        over = [(10.6-20*t, -7.6+5.6*sin(pi*(.12+.80*t))) for t in (i/14 for i in range(15))]
        under = [(x*.98, z-3.4+.6*abs(x)/10) for x, z in over]
        pts = over[:-3]+[(-5.4, 1.2), (-12.4, -6.6), (-5.0, -10.6)]+under[:-3][::-1]
    plate(pts, -8, 1.6, ink_red, None, .5, segments=1, line=wide(.6))


# --- job card --------------------------------------------------------------

def sheet(lines, root=None):
    page = at(0, 0, 0, 1, (0, 0, 0))
    box(-7.6, 7.4, -9.0, 8.8, 0, '#fffaf0', .6, .3, .5, page, glow=.4)
    for i, (z, x1) in enumerate(lines):
        box(-5.6, x1, z-.55*unit**.5, z+.55*unit**.5, -.5, '#8a6a50', .3, 0, 0, page)
    return page


LINES = ((6, 5.4), (3, 5.4), (0, 4.4), (-3, 5.4), (-6, 2.4))


def priority():
    sheet(LINES if not small else ((5.4, 5.4), (1.2, 5.4), (-2.8, 4.4), (-6.6, 2.4)))


def priority_on():
    priority()
    z = 6 if not small else 5.4
    path = [(7.4*cos(t)*.95, -3, z+2.5*sin(t)) for t in (2*pi*i/40 for i in range(40))]
    cord(path, .75*unit**.6, ink('#d8281a', .4, glow=.2), None, closed=True, line=wide(.2))


def private():
    """He turns away from the room and speaks behind his hand."""
    halo(-3, 5, 15, '#f3dc8a', 10, .9)
    coat = '#6f757b'
    person((-1.8, 0, 4.2), 3.5, coat, hat=('#4c5054', '#a82a1c'), turn=(6, 0, 40), tilt=(2, 0, 0), tie='#23262c')
    arm(None, [(-7.6, -5, -5), (-3.4, -9, -8.8), (3.0, -9, -3.4)], '#7f858b', r=2.6, tip=1.9, fist=0)
    hand((5.0, -9, .6), 2.2, (0, -62, 0), curl=(.12, .1, .12, .2), thumb=(40, .2), cuff=WHITE, spread=3)


def palm():
    # Centre the entire silhouette including the thumb. Odd-sized
    # cutouts start half a printed pixel left of the camera centre.
    x, z = (-2.0, -3.6) if small else (-2.85, -3.05)
    hand((x, 0, z), 4.85, (0, -90, 0), curl=(.04, .03, .04, .06), thumb=(44, .15), raised=True, cuff=WHITE, sleeve='#33465e',
         flip=-1, line=.23, reach=5)


def pen(x, z, tilt=38):
    root = at(x, -5, z, 1, (0, tilt, 0))
    stroke([(0, 0, 2.2), (0, 0, 11.5)], .95, '#1f3d66', root, .4)
    loft([(1.0, 0, 0, .7, .7), (2.6, 0, 0, .95, .95)], ink('#e8b43c', .3, .3), root, line=wide(.3))
    loft([(-.6, 0, 0, .06, .06), (1.1, 0, 0, .62, .62)], ink('#e9e4d4', .25, .3), root, line=wide(.35))


def edit():
    sheet(LINES if not small else ((5.4, 5.4), (1.2, 5.4), (-2.8, 4.4), (-6.6, 2.4)))
    pen(-.4, -3.4)


def edit_on():
    sheet(LINES if not small else ((5.4, 5.4), (1.2, 5.4), (-2.8, 4.4), (-6.6, 2.4)))
    stroke([(-5.4, -2, 5.4), (5.4, -2, 4.6), (-4.8, -2, -5.2), (3.0, -2, -5.6)], .7*unit**.6, '#d8281a', glow=.2, line=.15)
    pen(3.2, -5.4)


def hatbox():
    root = at(.6, 0, -3.4, 10.8, (13, 11, 14))
    felt = ink('#7d7f80', .75)
    k.fedora(root, felt, ink('#c0261a', .55, glow=.12), (0, 0, 0), -.75, wide(.5))


def repeat():
    red, hot = ink('#cc281a', .36, glow=.12), ink('#f08a1c', .4, glow=.3)
    r, w = 7.0, 3.1 if not small else 3.5
    path = [Vector((r*cos(t), r*sin(t))) for t in (radians(214-300*i/40) for i in range(41))]
    k.cast(path, [w]*41, -2, 2.4, .7, red, None, line=wide(.55))
    # the head closes the turn at six o'clock
    plate([(-5.4, -7.2), (1.4, -2.4), (1.4, -12.0)], -3, 2.6, hot, None, .5, segments=1, line=wide(.55))
    box(-1.4 if not small else -1.7, 1.4 if not small else 1.7, -.4, 10.4, -4.4, '#fffaf0', 1.4, .3, .7, glow=.4)
    blob((0, -4.6, -2.0), (1.5, .8, 1.3), '#fffaf0', line=.6, glow=.4)


# --- the compact book's merchandise slip -----------------------------------

def bottle():
    glass, amber = ink('#cfd8c8', .12, glow=.2), ink('#c27a1e', .14, glow=.18)
    x = 1.6
    loft([(-18, x, 0, 6.0, 5), (-17, x, 0, 6.6, 5.4), (3.0, x, 0, 6.6, 5.4)], amber, None, line=wide(.7))
    loft([(2.8, x, 0, 6.6, 5.4), (6.4, x, 0, 6.4, 5.2), (10.4, x, 0, 3.0, 2.8), (17.0, x, 0, 2.3, 2.2)], glass, None, line=wide(.7))
    loft([(16.2, x, 0, 2.7, 2.6), (21, x, 0, 2.7, 2.6)], ink('#23201e', .4), None, line=wide(.6))
    box(x-5.4, x+5.4, -10.4, -.6, -6.4, WHITE, .6, .3, .4, glow=.2)
    box(x-4.4, x+4.4, -9.4, -1.6, -6.8, '#a8301e', .4, .2, 0)
    box(x-3.6, x+3.6, -8.6, -2.4, -7.1, '#f0dcae', .4, .2, 0, glow=.2)
    blob((x, -7.6, -5.5), (2, .5, 2), '#a8301e')
    box(x-5.2, x-4.0, -8, 12, -6.0, '#fff6e0', .3, .3, glow=.8)
    loft([(-18, -11.6, -4, 3.3, 3.1), (-9.4, -11.6, -4, 4.2, 4)], glass, None, line=wide(.6))
    loft([(-17, -11.6, -4.3, 3.35, 3.2), (-12.4, -11.6, -4.3, 3.85, 3.7)], amber, None, line=0)


def cash():
    look(26)
    root = at(0, 0, -1, 9, (0, 0, 14))
    for j in range(3):
        slab = at(.14*j-.1, .06*j, -.95+j*.62, 1, (-90, 0, 4*j-3), root)
        box(-2.45, 2.45, -1.1, 1.1, -.5, '#c3cba6', .5, .05, .5, slab, glow=.1)
        for z in (-.4, -.28, -.16):
            box(-2.46, 2.46, -1.11, 1.11, z, '#7d8a64', .04, 0, 0, slab)
        note((0, -.56, 0), 1.0, (0, 0, 0), slab, line=0)
        box(-.42, .42, -1.14, 1.14, -.64, '#b8801e' if j < 2 else '#d9a136', .66, .03, .3, slab)


def vase():
    clay = ink('#33383a', .28)
    loft([(-21, 0, 0, 7.4, 6.4), (-19.6, 0, 0, 7.6, 6.6), (-18.6, 0, 0, 3.4, 3.2), (-16.4, 0, 0, 2.8, 2.8), (-10, 0, 0, 7.4, 7),
          (-3, 0, 0, 10.0, 9), (3, 0, 0, 10.2, 9.2), (7.4, 0, 0, 7.4, 7), (9.6, 0, 0, 3.8, 3.6), (14, 0, 0, 3.3, 3.2), (17.4, 0, 0, 5.4, 5),
          (18.8, 0, 0, 7.4, 6.8), (19.8, 0, 0, 7.4, 6.8)], clay, None, line=wide(.7))
    for s in (-1, 1):
        stroke([(s*4, 0, 13.4), (s*8.8, 0, 14.6), (s*11.6, 0, 9), (s*9.2, 0, 3.4)], .95, clay, line=.6, soft=8)
    band = ink('#c8742c', .5)
    for z, r in ((5.0, 9.4), (-6.0, 9.2)):
        cord([(r*cos(2*pi*i/60), r*.9*sin(2*pi*i/60), z) for i in range(60)], .55, band, closed=True, line=0)
    # a key pattern between the two bands
    for i in range(-3, 4):
        x = i*2.9
        y = -9.4*max(0, 1-(x/10.4)**2)**.5-.2
        box(x-.9, x+.9, -2.4, 1.6, y, band, .6, .1)
        box(x-.35, x+.35, -1.6, .9, y-.3, clay, .6, 0)


def visitor_figure(where, scale, turn=(4, 0, 158)):
    coat = '#bd7a2e'
    root = person(where, scale, coat, hat=('#3f6f9c', '#1e3450'), turn=turn, eyes=False, skin='#dca273')
    loft([(-2.2, 0, .2, 1.6, 1.1), (-1.3, 0, .25, 1.15, .95)], ink('#a85f22', .8), root, line=wide(.35))
    for s in (-1, 1):
        arm(root, [(s*2.4, 0, -2.5), (s*3.1, -.2, -4.4), (s*2.6, -.8, -6.4)], '#c98a3a', r=.85, tip=.7, fist=0)
    return root


def clerk_figure(where, scale, turn=(4, 0, 24)):
    root = person(where, scale, '#8a5528', hat=('#4a2c1a', '#c0261a'), turn=turn, eyes=False, tie='#23364e')
    for s in (-1, 1):
        trouser(root, [(s*.85, 0, -5), (s*.95, 0, -9.6)], '#4a688c', 1.05, .85)
        shoe((s*.95, -.2, -10.6), .5, (0, 0, -90+s*20), '#3a1f14', root)
        arm(root, [(s*2.4, 0, -2.5), (s*3.1, -.1, -4.2), (s*2.8, -.6, -6.0)], '#8a5528', r=.75, tip=.6, fist=.55)
    return root


def stoop():
    wall('#8d8f88')
    halo(0, 20, 26, '#b9b8a8', 15.9, .6)


def doorway(top, foot):
    box(-9.4, 9.4, foot-4, top, 13, '#6b3a1e', 1, 0)
    box(-8, 8, foot-4, top-1.4, 12.4, '#dba650', .5, 0, glow=.45)
    for s in (-1, 1):
        box(s*7.4-1.4, s*7.4+1.4, foot-4, top-1.4, 11, '#8a4a24', 1, .3, .4)


def visitor():
    stoop()
    visitor_figure((-1.4, 0, 8.6), 4.6)


def visitor_on():
    visitor()
    hand((1.0, -16, -5.4), 2.9, (0, -90, 0), curl=(.04, .03, .04, .06), thumb=(44, .15), raised=True, cuff=None, flip=-1, skin='#fbf3dc',
         line=.7)


def clerk():
    doorway(40, -40)
    clerk_figure((0, 0, 10.4), 1.95)


def clerk_on():
    stoop()
    clerk_figure((-5.6, 0, 10.4), 1.95)
    # the way out: a lit doorway and an arrow through it
    box(1.6, 10.6, -7.6, 7.4, -2, '#fbf0d0', 1, .3, .7, glow=.4)
    box(3.4, 8.8, -5.6, 5.6, -2.6, '#4a5a48', .8, .1, .3)
    plate([(4.4, -1.6), (4.4, 1.6), (8, 1.6), (8, 4.4), (12.4, 0), (8, -4.4), (8, -1.6)], -6, 1.4, ink('#d0281a', .4, glow=.15), None, .3,
          segments=1, line=wide(.6))


def entrance():
    """The whole slip: a stone doorway, two callers and a blank brass plate."""
    wall('#6f7370')
    for i in range(14):
        z = 47-i*7
        box(-60, 60, z-.35, z+.35, 15.6, '#565a58', .6, 0)
        for x in range(-60, 61, 16):
            box(x+(i % 2)*8-.35, x+(i % 2)*8+.35, z-7, z, 15.6, '#565a58', .6, 0)
    halo(0, 24, 44, '#a8a898', 15.4, .5)
    # the callers stand exactly where their own keys are laid over the slip
    stone = '#b3b2a0'
    for grow, y, tone in ((4.4, 9, stone), (1.6, 7, '#8f8f80')):
        for s in (-1, 1):
            box(s*(10+grow/2)-grow/2-.4, s*(10+grow/2)+grow/2+.4, -15, 24+grow, y, tone, 6, .4, .5)
        box(-10-grow, 10+grow, 23, 26+grow, y-.6, tone, 6, .4, .5)
    box(-9.4, 9.4, 32.6, 41.4, 7, '#d6c48c', 3, .6, .6)
    for i in range(3):
        box(-5.6+i*4.4, -3.4+i*4.4, 34.6, 39.4, 6.2, '#4a3a20', 1, .2)
    doorway(24, -14)
    for j, (z, half) in enumerate(((-17.5, 16), (-21.5, 21))):
        box(-half, half, z, z+4, 2-j*6, '#c9c4b0', 8, .5, .5)
    clerk_figure((0, 2, 13.4), 1.95)
    visitor_figure((-18.4, -18, 7.1), 4.6)
    dark = person((25, -10, 10.0), 3.3, '#3a3a2c', hat=('#2c2a22', '#121010'), turn=(4, 0, -118), eyes=False)
    for s in (-1, 1):
        trouser(dark, [(s*.6, 0, -5), (s*1.1, 0, -9)], '#2c2a22', 1.0, .8)
    brass = k.foil((.05, '#5e4a1e'), (.40, '#8f7a3c'), (.62, '#b8a25a'), (.85, '#e2d08c'), (.97, '#fff3c4'))
    plate([(-46, -46), (46, -46), (46, -21), (-46, -21)], -70, 4, brass, None, 1.6, line=wide(.9))
    plate([(-42.6, -43), (42.6, -43), (42.6, -24), (-42.6, -24)], -71, 1.4, ink('#a08c4a', .5), None, .8, line=wide(.4))


def trade():
    """Manage the shop: an embossed brass frontage, awning, windows and door."""
    brass = k.foil((.05, '#4e3c18'), (.36, '#857038'), (.60, '#b09a54'), (.85, '#e2d08c'), (.97, '#fff3c4'))
    box(-60, 60, -30, 30, 6, '#a08c4a', 1, 0)
    dark = ink('#3a2a14', .7)
    box(-34, 34, -8.4, -6.6, 0, brass, 4, .4, .5)
    box(-31, 31, -7, 3.4, 2, '#7a6630', 2, .2, .4)
    for x in (-25, -14.6, 14.6, 25):
        box(x-4.4, x+4.4, -5.6, 1.6, 1, '#f3e6b4', 1, .2, .5, glow=.35)
        box(x-.35, x+.35, -5.6, 1.6, .6, dark, .5, 0)
    box(-6.2, 6.2, -7, 2.6, 0, brass, 2, .3, .5)
    box(-3.4, 3.4, -5.6, 1.4, -.6, '#4a2c1a', 1, .2, .4)
    blob((2.0, -1.6, -2.4), .7, '#f6d862', glow=.3)
    for i in range(16):
        x = -32+i*4
        shape([(x, 8.2), (x+4, 8.2), (x+4.6*(1 if x > -2 else .9)+.0, 2.2), (x-(.4 if x < 0 else -.4), 2.2)], -3-.01*(i % 2),
              '#a82a1c' if i % 2 else '#f3e6c4', 1, .1, .3, glow=.15)


BUILDERS = {'deal': deal, 'setup': setup, 'books': books, 'collect': collect, 'rate': rate, 'ship': ship, 'donate': donate,
            'guard': guard, 'patrol': patrol, 'explore': explore, 'recruit': recruit, 'walk': walk,
            'bribe': bribe, 'warn': warn, 'extort': extort, 'raid': raid, 'captive': captive,
            'smash': smash, 'punch': punch, 'torch': torch, 'bomb': bomb, 'hit': hit, 'ambush': ambush,
            'drawer': drawer, 'promote': promote, 'transfer': transfer,
            'priority': priority, 'priority-on': priority_on, 'private': private, 'palm': palm, 'edit': edit, 'edit-on': edit_on,
            'fedora': hatbox, 'repeat': repeat, 'bottle': bottle, 'cash': cash, 'vase': vase, 'entrance': entrance,
            'visitor': visitor, 'visitor-on': visitor_on, 'clerk': clerk, 'clerk-on': clerk_on, 'trade': trade}


def main(folder, names, plan=plan, builders=BUILDERS, prefix='order-'):
    """Render a sitting: every subject of `plan`, or just the named ones."""
    global small, unit
    folder.mkdir(parents=True, exist_ok=True)
    if set(builders) != set(plan.SUBJECTS):
        raise ValueError('The models and the print plan name different subjects')
    for name in names or builders:
        for cut, (canvas, span) in plan.cuts(name).items():
            k.inks.clear()
            k.studio()
            k.scene.cycles.samples = 64
            k.scene.render.resolution_x = k.scene.render.resolution_y = plan.SIDE
            small, unit, k.INK = cut == 'small' and name not in plan.ONLY_SMALL, span/canvas, '#1c1210'
            k.scene.camera.data.ortho_scale = span
            builders[name]()
            k.scene.render.filepath = str(folder/f'{prefix}{name}-{cut}.png')
            bpy.ops.render.render(write_still=True)


if __name__ == '__main__':
    target, *subjects = sys.argv[sys.argv.index('--')+1:]
    main(Path(target).resolve(), subjects)
