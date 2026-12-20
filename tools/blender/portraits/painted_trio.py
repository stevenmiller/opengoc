# SPDX-License-Identifier: GPL-3.0-or-later
"""Three half-length sitters for the painted tab. Blender 5.2, -- OUT.

The portrait rig looks up +Y. Stage the two flankers behind the coat so
that their shoulders overlap but their faces each have a clear silhouette.
The paper, paint strokes and printing are a separate pass in ui_art.
"""
from math import cos, exp, pi, sin
from pathlib import Path
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from portraits import classic, render
from vehicles.render import remove_stamps

IVORY = 'fff0d1'
GOLD = 'efb458'


def fedora(m, felt, ribbon, tilt):
    """Finger dents at the front of the crown, snap down over one eye."""
    def shape(x, y, z, a):
        dent = exp(-((abs(x)-10)/5)**2 - ((z-71)/6)**2) * max(0, cos(a))
        edge = max(0, (abs(x)-17)/11)
        return x-1.2*dent, y+5*dent, z+tilt*x+edge**2*2.2-2.2*cos(a)*min(1, abs(y)/6)-3.6*dent

    m.loft(felt, [(56, .1, .1, 0), (56, 26, 28, -1), (56.5, 28, 30, -1),
                  (57.5, 28, 30, -1), (58, 26, 28, -1), (58, .1, .1, 0)], shape, 96)
    m.loft(felt, classic.smooth([(57, 19, 21, 0), (64, 18.8, 21, 0), (72, 17, 19, 0),
                                 (76, 15.5, 17.5, 0), (77, 12, 15, 0), (74, 7, 10, 0),
                                 (74.3, .1, .1, 0)]), shape, 96)
    m.loft(ribbon, [(58, 19.35, 21.5, 0), (63, 19.25, 21.4, 0),
                    (64, 19.2, 21.4, 0), (64.3, 18, 20, 0)], shape, 96)


def shirt(m, cloth, tie):
    m.loft(cloth, classic.smooth([(-26, 37, 21, 1), (-1, 39, 21, 1), (9, 36, 19, 0),
                                  (14, 31, 17, 0), (18, 19, 14, 0), (22, 11, 10, 0),
                                  (22, .1, .1, 0)]))
    m.patch([[(-w, y, z), (0, y-2, z-2 if z == 22 else z), (w, y, z)] for w, y, z in
             [(1, -22, -13), (8, -21, 4), (12, -17, 15), (10, -13, 22)]], IVORY)
    m.loft(tie, [(-8, 3.8, 1.5, -23), (2, 3.8, 2, -23), (12, 2, 1, -22)])
    m.loft(tie, [(10, 2, 1, -22), (14, 3.7, 3, -22), (16, 3, 2, -21), (16, .1, .1, -21)])
    for s in (-1, 1):
        m.patch([[(6*s, -24, 8), (6.2*s, -24, 8)], [(1.5*s, -23, 16), (12*s, -20, 14)],
                 [(8*s, -12, 23), (11*s, -11, 22)]], IVORY)


def suit(m, overcoat):
    wool, lining, silk = ('a3663e', '474432', 'b41613') if overcoat else ('495541', '353b2b', 'ab5722')
    shirt(m, wool, silk)
    for s in (-1, 1):
        def fold(ink, *rows):
            m.patch([[(s*x, y, z) for x, y, z in row] for row in rows], ink)

        fold(lining, ((0, -27, -21), (10, -24, -21)), ((0, -28, -4), (14, -25, 0)),
             ((11, -21, 15), (14, -19, 14)), ((11, -13, 22), (13, -14, 21)))
        # Peak lapel with a turned-back top and a small break at the gorge.
        facing = classic.shade(wool, 1.11)
        fold(facing, ((6, -29, -22), (9, -27, -22)), ((10, -28, -4), (19, -22, -2)),
             ((12, -25, 9), (26, -19, 10)), ((12, -24, 12), (17, -22, 11)))
        m.cord(classic.shade(wool, 1.23), [(s*10, -28, -4), (s*12, -25, 9), (s*25, -19, 10)], [.08, .57, .1])
        fold(wool, ((12, -25, 10), (23, -19, 14)), ((10, -17, 22), (15, -16, 21)))
        m.cord(classic.shade(wool, .78), [(s*12, -25, 11), (s*24, -19, 14)], .34)
        m.cord(classic.shade(wool, .83), [(s*27, -12, 6), (s*29, -14, -3), (s*29, -16, -20)], [.1, .42, .65])
    if overcoat:
        m.bead(GOLD, 0, -28, -5, 1, 1, 1)
        for j in range(23):
            t = j/22
            m.bead('ffe2a1' if j % 2 else GOLD, t*12, -30, -5+6*t-5*sin(pi*t), .53, .45, .61)
    else:
        m.patch([[(20, -21, -4), (32, -15, -3)], [(24, -20, 1), (29, -17, 1.6)]], IVORY)


def folded_arms(m, skin):
    shirt(m, 'dfcba9', '981414')
    for s in (-1, 1):
        m.patch([[(s*x, y, z), (s*(x+4), y+1, z)] for x, y, z in
                 [(18, -22, -15), (17, -21, 4), (16, -18, 15), (14, -12, 19)]], '714531')
        m.cord('f3e4c9', [(s*27, -2, 12), (s*32, -5, 5), (s*35, -11, -2),
                          (s*33, -17, -12)], [4, 9, 9, 8])
        m.cord(IVORY, [(s*31, -11, 4), (s*29, -17, -2), (s*27, -21, -9)], [9, 10, 9])
    m.cord(skin, [(25, -17, -9), (22, -24, -11), (-7, -26, -5), (-20, -22, 2)], [6, 6, 5, 4])
    m.cord(IVORY, [(29, -18, -7), (25, -23, -8), (21, -25, -10)], [9, 9.4, 8.9])
    m.cord('ecd5ab', [(23, -25, -9), (20, -26, -10)], [9.5, 9.7])
    m.cord(skin, [(-30, -17, -11), (-23, -32, -13), (0, -36, -7), (15, -32, -.7)], [6, 7, 6, 4.6])
    m.cord(IVORY, [(-26, -29, -12), (-21, -32, -12), (-17, -33, -12)], [8, 8.8, 8.5])
    m.bead(skin, 16, -32, .4, 6, 4.5, 5.6)
    for j in range(4):
        m.cord(skin, [(16, -34, 4-j*2.2), (21, -33, 4.1-j*2.2),
                      (24-j*.9, -30, 3-j*2.6)], [1.6, 1.34, 1.1])
    m.cord(skin, [(12, -32, 1), (14, -31, 5), (17, -30, 7)], [2, 1.5, .7])


def sitter(n, x, depth, top, scale, turn, slant):
    m = render.Model()
    skin, hair, felt, ribbon = [('df9c68', '372219', '716539', '341c10'),
                                ('e7a476', '382116', 'ffe2b5', '26170f'),
                                ('da9d73', '482318', '791623', '2d1011')][n]
    f = [classic.Features(-.3, -.6, .65, smile=.12), classic.Features(1.15, 2.15, .45, smile=-.26),
         classic.Features(-.55, .55, -.2, smile=-.49)][n]
    front, eye = classic.head(m, f, skin, False, n == 0, n == 1)
    classic.eyes(m, f, (2, 1, 0)[n], False, hair, skin, front, eye)
    classic.lips(m, f, (2, 1, 0)[n], skin, hair, False, front)
    # At book size the eyes are just two flecks of reflected light.
    for s in (-1, 1):
        m.bead('281a17', *front(s*eye, 47.1, 1.26), 1.42, .5, 1.33)
        m.bead('fff5d5', *front(s*eye-.63, 47.65, 1.85), .55, .3, .44)
        m.cord(hair, [front(s*eye+t, 48.25-.11*t*t, 1) for t in (-3, -1, 1, 3)],
               [.09, .51, .49, .1])
    classic.hairdo(m, f, n, hair, False, n == 0)
    fedora(m, felt, ribbon, slant)
    m.vertices = [(x*cos(turn)-y*sin(turn), x*sin(turn)+y*cos(turn), z) for x, y, z in m.vertices]
    m.loft(classic.shade(skin, .88), [(14, 12, 11, 0), (23, 10, 10, 1), (35, 10, 10, 3)])
    start = len(m.vertices)
    if n == 2:
        folded_arms(m, skin)
    else:
        suit(m, n == 1)
    # Open the neckline in front and turn the two outside shoulders in.
    m.vertices[start:] = [(x, y, z-5*max(0, 1-abs(x)/10)*max(0, min(1, (z-15)/6)))
                          for x, y, z in m.vertices[start:]]
    obj = m.place(x)
    obj.scale = (scale,)*3
    obj.location.y, obj.location.z = depth, -top-77*scale
    obj.rotation_euler.z = (.24, -.12, -.18)[n]


def main(out):
    scene = render.studio.init()
    scene.cycles.samples = 32
    scene.camera.location = (39, -220, -21)
    scene.camera.data.ortho_scale = 78
    scene.render.resolution_x, scene.render.resolution_y = 1248, 672
    # A low window on the right cuts across the noses, just under the
    # brims. A narrow light from behind separates the felt from the wall.
    rig = [((10, -7, 4), 4.55, .27, (1, .9, .81)),
           ((-5, -8, 1), .48, .64, (1, .84, .76)),
           ((0, -5, -4), .18, .7, (1, .66, .45)),
           ((-6, 4, 5), 4.3, .38, (1, .82, .61))]
    lights = sorted((o for o in scene.objects if o.type == 'LIGHT'), key=lambda o: o.name)
    for lamp, (direction, energy, angle, colour) in zip(lights, rig, strict=True):
        lamp.rotation_euler = Vector(direction).to_track_quat('Z', 'Y').to_euler()
        lamp.data.energy, lamp.data.angle, lamp.data.color = energy, angle, colour
    # The camera is orthographic: step the man on the left back past
    # the shadow of the central brim without changing the framing.
    sitter(0, 12.9, 29, 6.3, .404, .25, .16)
    sitter(2, 64.2, 5, 5, .403, -.27, -.11)
    sitter(1, 38.5, -17, 1.9, .453, .33, -.10)
    out.mkdir(parents=True, exist_ok=True)
    path = out / 'sitters.png'
    scene.render.filepath = str(path.resolve())
    bpy.ops.render.render(write_still=True)
    remove_stamps(path)


if __name__ == '__main__':
    main(Path(sys.argv[sys.argv.index('--')+1]))
