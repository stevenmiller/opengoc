# SPDX-License-Identifier: GPL-3.0-or-later
"""A right hand laying a sheet of paper in the safe, with its cuff and sleeve. Blender 5.2.

The owner of the safe stands at the left and reaches across: the back of his hand is
towards the lens, so the thumb is uppermost. Four fingers rest on the face of the page
and the thumb goes over its edge to hold it from behind. The page lies at y = -30,
nearer things at lower y.
"""
from math import cos, exp, pi, radians, sin

from mathutils import Vector

import tab_profile
from key_models import ball, cord, curve, fuse, ink, mesh, outline, seat

LENS = Vector((0, -1, 0))

WRIST = Vector((-15.4, -32.9, -14.9))
SIZE = .84                                     # against the page: a hand is about as long as a deed is wide
REACH = Vector((cos(radians(9)), 0, sin(radians(9))))
UPPER = Vector((-REACH.z, 0, REACH.x))         # across the hand, to the thumb side


def at(along, across, lift=0.):
    """A place in the hand's own frame, before SIZE: from the wrist, across it, and off the page."""
    return WRIST+REACH*along+UPPER*across+LENS*lift


# Knuckle, middle joint, end joint and tip of each finger, then its thickness.
FINGERS = (
    (at(14.6, 4.7, 1.2), at(19.6, 5.6, 2.4), at(23, 5.9, .4), at(25.3, 5.7, -1.7), 1.26),         # index
    (at(15.2, 1.6, 1.8), at(21.2, 2.0, 3.2), at(25.2, 2.1, .8), at(27.8, 2.0, -1.7), 1.32),       # middle
    (at(14.6, -1.5, 1.5), at(20.2, -1.6, 2.8), at(24.0, -1.7, .6), at(26.5, -1.8, -1.8), 1.24),   # ring
    (at(13.2, -4.3, .7), at(17.4, -5.1, 1.7), at(20.3, -5.4, 0), at(22.4, -5.5, -2.0), 1.08),     # little
)
ELBOW = Vector((-44, -34, -31))


def tube(stations, material, root, n=48, line=.3, ripple=None):
    """Oval rings along a path: (centre, half-width in the picture, half-depth)."""
    points, count = [], len(stations)
    centres = [Vector(s[0]) for s in stations]
    for i, (centre, wide, deep) in enumerate(stations):
        way = centres[min(i+1, count-1)]-centres[max(i-1, 0)]
        if way.length < 1e-4 or i and (centres[i]-centres[i-1]).dot(centres[1]-centres[0]) < 0:
            way = centres[1]-centres[0]            # the hem turns back inside itself
        way.normalize()
        side = way.cross(LENS).normalized()
        for k in range(n):
            t = 2*pi*k/n
            swell = 1+(ripple(i, t) if ripple else 0)
            points.append(centres[i]+side*wide*swell*cos(t)+LENS*deep*swell*sin(t))
    faces = [(i*n+k, i*n+(k+1) % n, (i+1)*n+(k+1) % n, (i+1)*n+k) for i in range(count-1) for k in range(n)]
    return mesh(points, faces, material, root, smooth=True, line=line)


def nail(joint, tip, size, material, root, facing=LENS, rise=0.):
    """A curved plate set in the back of the last joint, not a bead stuck on it."""
    way = (tip-joint).normalized()
    up = (facing-way*facing.dot(way)).normalized()
    side = way.cross(up)
    rows, cols, points = 9, 11, []
    for j in range(rows):
        v = j/(rows-1)
        wide = size*.80*(1-.55*max(0, .22-v)/.22-.35*max(0, v-.82)/.18)
        for i in range(cols):
            u = 2*i/(cols-1)-1
            points.append(tip+way*(size*(-1.0+1.75*v))+side*wide*u+up*(rise+size*(.99-.30*u*u-.20*max(0, v-.5)**2*4)))
    faces = [(j*cols+i, j*cols+i+1, (j+1)*cols+i+1, (j+1)*cols+i) for j in range(rows-1) for i in range(cols-1)]
    return mesh(points, faces, material, root, smooth=True, line=0)


def creases(joint, before, after, size, material, spread, root, facing=LENS):
    """Short folds of skin across the back of a joint."""
    way = (Vector(after)-Vector(before)).normalized()
    up = (facing-way*facing.dot(way)).normalized()
    side = way.cross(up)
    for shift in spread:
        arc = []
        for i in range(9):
            t = radians(-52+13*i)
            bow = .16*cos(t*1.6)*(1 if shift >= 0 else -1)
            arc.append(Vector(joint)+way*(shift+bow)+side*size*1.0*sin(t)+up*size*1.0*cos(t))
        cord(arc, lambda t: .02+.055*sin(pi*t), material, root, line=0, n=6)


def skin():
    material = ink('#e4a67d', .5)
    spots = []
    for knuckle, middle, end, tip, _ in FINGERS:
        for joint, size, strength in ((knuckle, 2.4, .5), (middle, 1.7, .55), (end, 1.2, .35), (tip, 1.7, .45)):
            spots.append(((joint.x, joint.z), (size, size), (1.0, .68, .60), strength))
    for a, b in zip(FINGERS, FINGERS[1:]):           # shaded webs between the fingers
        web = a[0].lerp(b[0], .5)+REACH*2.2
        spots.append(((web.x, web.z), (2.6, .9), (.62, .44, .38), .7))
    low = at(8, -5.6)
    spots.append(((low.x, low.z), (8, 2.2), (.74, .58, .52), .5))
    tab_profile.stain(material, '#e4a67d', spots, 1)
    shader = material.node_tree.nodes['Principled BSDF']
    shader.inputs['Specular IOR Level'].default_value = .32
    shader.inputs['Subsurface Weight'].default_value = .10
    shader.inputs['Subsurface Radius'].default_value = (.9, .35, .2)
    shader.inputs['Subsurface Scale'].default_value = 1
    tab_profile.grain(material, .55, .035)
    return material


def fingers(tone):
    clay = []
    for i, (knuckle, middle, end, tip, r) in enumerate(FINGERS):
        a, b, c, d = knuckle, middle, end, tip
        path = curve([a-(b-a)*.22, a, a.lerp(b, .5)+LENS*.12, b, b.lerp(c, .5), c, d], 8)
        n = len(path)-1

        def girth(t, r=r):
            # Fuller at the joints, narrowest just before them, and a soft pad at the tip.
            at = t*6
            return r*(1.12-.045*at+.10*exp(-((at-3)/.42)**2)+.07*exp(-((at-5)/.36)**2)
                      + .16*exp(-((at-1)/.7)**2)-.05*exp(-((at-4.2)/.4)**2))
        clay.append(cord(path, girth, tone, line=0, n=20))
        clay.append(ball(d, (r*.92, r*.86, r*.88), tone, line=0))
        # The bone behind each knuckle, with only a hint of tendon near the joint.
        base = at(2.6, 2.1-1.45*i, .2)
        clay.append(cord(curve([base, base.lerp(a, .5)+LENS*.4, a], 8), lambda t: 2.35-.35*t, tone, line=0, n=16))
        clay.append(cord(curve([base.lerp(a, .45)+LENS*2.35, base.lerp(a, .75)+LENS*2.45, a+LENS*1.5], 8),
                         lambda t: .1+.16*t, tone, line=0, n=10))
        clay.append(ball(a+LENS*.5, (1.8, 1.5, 1.65), tone, line=0))
        clay.append(ball(base, (2.3, 2.2, 2.3), tone, line=0))
    # The rounded heel below the little finger.
    clay += [ball(at(5.4, -3.4, .1), (4.4, 2.2, 2.3), tone, line=0), ball(at(9.6, -4.0, .3), (4, 2.1, 2.1), tone, line=0)]
    # Flesh over the bones: a gently domed back, not a rake.
    for t, wide in ((.12, 3.7), (.32, 4.3), (.52, 4.8), (.72, 4.9), (.88, 4.6)):
        clay.append(ball(at(15*t, .15, .45+.4*t), (3.6, 2.65, wide), tone, line=0))
    return clay


# The thumb is set a quarter turn from the fingers: its nail looks up and only partly at us.
THUMB = at(1.4, 1.4, .3), at(7.0, 5.9, 1.5), at(10.6, 8.2, .3), at(17.0, 9.3, -6.4)
THUMB_BACK = (UPPER*.62+LENS*.78).normalized()


def thumb(tone):
    """Wrist, base knuckle, waist, middle joint and a broad tip that hooks behind the page."""
    root, knuckle, joint, tip = THUMB
    bone = cord(curve([root, root.lerp(knuckle, .5)+UPPER*.25, knuckle], 10), lambda t: 2.3-.62*t, tone, line=0, n=20)
    shaft = cord(curve([knuckle, knuckle.lerp(joint, .5)+UPPER*.1, joint], 10),
                 lambda t: 1.66-.34*sin(pi*min(1, t*1.12))**1.5-.04*t, tone, line=0, n=20)
    end = cord(curve([joint, joint.lerp(tip, .5)+THUMB_BACK*.18, tip], 10),
               lambda t: 1.52-.12*exp(-((t-.22)/.14)**2)+.10*exp(-((t-.6)/.25)**2)-.25*t**4, tone, line=0, n=20)
    swell = [ball(knuckle+THUMB_BACK*.34, (1.75, 1.6, 1.6), tone, line=0), ball(joint+THUMB_BACK*.12, (1.55, 1.5, 1.5), tone, line=0),
             ball(tip, (1.25, 1.2, 1.2), tone, line=0)]
    # The tendon that stands up when a thumb pulls back, and the muscle in the web.
    cable = cord(curve([at(1.8, 2.0, 2.3), at(4.4, 4.2, 2.75), knuckle+THUMB_BACK*1.75, joint+THUMB_BACK*1.35], 8),
                 lambda t: .16+.2*sin(pi*t), tone, line=0, n=10)
    web = [ball(at(7.6, 4.0, .5), (3.5, 1.9, 1.9), tone, line=0), ball(at(5.2, 2.6, .5), (4.4, 2.3, 2.9), tone, line=0),
           cord(curve([knuckle.lerp(joint, .22), at(10.4, 5.7, .1), at(13.4, 5.2, .3)], 8), .62, tone, line=0, n=12)]
    return [bone, shaft, end, *swell, cable, *web]


def hand(root):
    tone = skin()
    # The wrist: two forearm bones side by side make it flat, and it runs on into the cuff.
    way = (ELBOW-WRIST).normalized()
    side = way.cross(LENS).normalized()
    wrist = [cord([WRIST+side*s-way*5, WRIST+side*s, WRIST+side*s+way*4, WRIST+side*s+way*9], lambda t: 2.75-.35*sin(pi*t*.9),
                  tone, line=0, n=24) for s in (-1.25, 1.25)]
    # The styloid of the ulna, on the little-finger side.
    bone = ball(at(-1.2, -2.3, 1.9), (1.3, .9, 1.1), tone, line=0)
    solid = fuse([*fingers(tone), *thumb(tone), *wrist, bone], .13, tone, root, line=0, soften=6)
    outline(solid, .26)
    fold, plate_ = ink('#99573f', .7), ink('#f6c7ae', .4, glow=.12)
    for knuckle, middle, end, tip, r in FINGERS:
        creases(middle, knuckle, end, r*1.13, fold, (-.4, 0, .4), root)
        creases(end, middle, tip, r*1.0, fold, (-.2, .2), root)
        nail(end, tip, r*.95, plate_, root)
    _, knuckle, joint, tip = THUMB
    creases(joint, knuckle, tip, 1.68, fold, (-.5, -.12, .28), root, THUMB_BACK)
    creases(knuckle, THUMB[0], joint, 2.0, fold, (.15,), root, THUMB_BACK)
    nail(joint, joint.lerp(tip, .76), 1.62, plate_, root, THUMB_BACK, .16)


def sleeve(root):
    """A starched double cuff with its link, and the end of a jacket sleeve."""
    way = (ELBOW-WRIST).normalized()
    linen, wool = ink('#fbf5e6', .75), ink('#2b3444', .9)
    tab_profile.grain(linen, .5, .03)
    tab_profile.grain(wool, .7, .10, mottle=.18)
    down = lambda d: WRIST+way*d+Vector((0, .1, 0))
    # Each hem has thickness: out along the outside, round the edge and back within.
    tube([(down(9), 5.0, 3.7), (down(5), 5.0, 3.7), (down(2.2), 4.95, 3.65), (down(1.75), 4.8, 3.5), (down(1.9), 4.45, 3.15),
          (down(6), 4.4, 3.1)], linen, root, ripple=lambda i, t: .018*sin(3*t+i), line=.26)
    side = way.cross(LENS).normalized()
    seam = [down(2.95)+side*4.98*cos(t)+LENS*3.72*sin(t) for t in (i*pi/16 for i in range(17))]
    cord(seam, .07, ink('#b9ad97', .8), root, line=0, n=6)
    link = down(4.0)+side*2.6+LENS*3.25
    ball(link, (.72, .4, .72), ink('#d9a441', .25, .8), root, line=.18)

    def folds(i, t):
        # Drag lines from the elbow, stronger away from the hem.
        depth = min(1, i/5)
        return depth*(.045*sin(2*t+i*1.05)+.035*sin(5*t-i*.8)+.05*exp(-((i % 5)-2.2)**2)*sin(t+.6))
    span = [(down(5.1), 5.5, 4.1), (down(4.75), 5.75, 4.35), (down(5.1), 5.95, 4.5)]
    hem = [(down(7.5), 5.2, 3.9), *span]
    body = [(down(6+2.2*i), 6.0+.17*i, 4.55+.1*i) for i in range(1, 13)]
    tube([*hem, *body], wool, root, n=72, ripple=lambda i, t: 0 if i < 4 else folds(i-3, t), line=.35)
    horn = ink('#161a22', .25)
    for d in (7.6, 10.2, 12.8):
        ball(down(d)+side*-2.9+LENS*3.95, (.78, .42, .78), horn, root, line=0)


def build():
    root = seat(tuple(WRIST*(1-SIZE)+Vector((0, .1, 0))), SIZE)
    sleeve(root)
    hand(root)
