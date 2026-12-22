# SPDX-License-Identifier: GPL-3.0-or-later
"""Studio strips for the fitted desk. Two samples per model unit; the pack sets book scale."""
from math import cos, pi, sin, tau
from pathlib import Path
from random import Random
import sys

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from office import props as t
from office.extension import desk_rig
from office.props import B, C, G, M, P, T, kit, lathe, ring


def coffee(p):
    # A heavy hotel china cup, fluted well and two lines of bottle-green slip.
    china = M('f4e6c8', .24)
    slip = M('285348', .27)
    lathe(p, 0, 0, 0, [(0, 0), (36, 0), (42, 1), (66, 8), (70, 11), (69, 13),
                       (65, 13), (42, 7), (38, 5), (29, 4), (0, 4)], china, 128)
    for r, z, width, mat in [(69, 12.9, .9, t.gold), (64, 12.9, 1.4, slip), (60, 12, .55, slip),
                             (34, 4.7, .9, china)]:
        ring(p, 0, 0, z, r, width, mat)
    cup = G(p, 0, 0, 4, .54)
    lathe(cup, 0, 0, 0, [(0, 0), (24, 0), (26, 2), (26, 6), (32, 10), (37, 21),
                         (41, 52), (42, 59), (41, 61), (38, 61), (37, 58), (33, 25),
                         (26, 14), (0, 14)], china, 112)
    ring(cup, 0, 0, 61, 41, .8, t.gold)
    ring(cup, 0, 0, 58, 37.3, .68, slip)
    P(cup, [(38, 0, 49), (49, 0, 53), (56, 0, 52), (60, 0, 48), (61, 0, 40),
            (58, 0, 33), (50, 0, 26), (34, 0, 19)], 4.7, china)
    P(cup, [(41, 0, 52), (49, 0, 57.6), (56, 0, 56.6), (63, 0, 51)], .78, t.gold)
    C(cup, 0, 0, 49, 36.6, 2, M('301309', .205), .4, 112)
    ring(cup, 0, 0, 51, 35.6, 1, M('925025', .25))
    rng = Random(170)
    for _ in range(96):
        a = rng.gauss(2, .64)
        r = 35 - rng.expovariate(.48)
        C(cup, r*cos(a), r*sin(a), 51, rng.uniform(.22, 1.12), .43, 'c49352', .2, 12)
    # A teaspoon lies across the near rim, below the handle.
    spoon = G(p, -12, 49, 11, .45)
    silver = M('d9d6c9', .23, .91)
    bowl = lathe(spoon, -40, 0, 0, [(0, 0), (6, 1), (9, 4), (9, 5), (5, 2), (0, 1)], silver)
    bowl.scale.x = 1.55
    P(spoon, [(-28, 0, 4), (16, 0, 3), (34, 0, 4)], 1.8, silver)
    stem = lathe(spoon, 16, 0, 3, [(1, 0), (2, 5), (2.7, 21), (4.7, 36),
                                    (4.4, 40), (3, 43), (0, 44)], silver)
    stem.rotation_euler.y = pi/2 + .052
    stem.scale.x = .44


def pen(p):
    # Posted cap, chased barrel, two-tone nib. Run the lathe axis down the desk.
    case = G(p, 0, 0, 8, -.24)
    axis = G(case)
    axis.rotation_euler.x = pi/2
    lacquer = M('65221b', .2, .14)
    lathe(axis, 0, 0, 0, [(0, -84), (5, -83), (7, -79), (7, -31), (6, -29),
                           (6, 37), (4, 48), (4, 57), (5, 60), (0, 61)], t.black)
    C(axis, 0, 0, -77, 7.4, 44, lacquer, 1)
    C(axis, 0, 0, -29, 6.2, 66, lacquer, 1)
    for y, r, h in [(-79, 7, 2), (-38, 7.6, 1), (-35, 7.6, 3.7), (-30, 6.8, 1),
                    (36, 6.3, 2), (40, 5.8, 1), (58, 5.4, 2)]:
        C(axis, 0, 0, y, r, h, t.gold, .4)
    P(case, [(0, -79, 6), (0, -76, 9), (0, -48, 9), (0, -46, 8)], 1.4, t.gold)
    C(case, 0, -47, 7, 2, 3.4, t.gold, .9)
    for sign in (-1, 1):
        t.mesh(case, [(0, 59, 3), (5*sign, 59, 1), (7*sign, 68, 1), (0, 84, 2),
                      (0, 68, 4)], [(0, 1, 2, 4), (4, 2, 3)], t.gold)
        P(case, [(4*sign, 62, 2), (5*sign, 68, 2), (sign, 79, 2.6)], .53, t.cream)
    P(case, [(0, 68, 4), (0, 84, 2)], .46, t.black)
    C(case, 0, 68, 4, 1.18, .3, t.black)


def timepiece(p):
    q = G(p, -9, 25, 0, -.39)
    case = M('cc994d', .26, .78)
    C(q, 0, 0, 0, 32, 12, case, 5)
    ring(q, 0, 0, 11, 29, 2.1, t.gold)
    C(q, 0, 0, 11, 27.5, 1.7, t.cream, .65)
    ring(q, 0, 0, 12.8, 25, .36, t.bronze)
    for i in range(60):
        a = i*tau/60
        B(q, 24*sin(a), -24*cos(a), 13, .65, 2.8 if i % 5 == 0 else 1.2, .3, t.black, 0, a)
        if i % 5 == 0:
            T(q, 19*sin(a), -19*cos(a), 13, i//5 or 12, 6.5, t.black)
    ring(q, 0, 12, 13, 5, .4, t.bronze)
    P(q, [(0, 12, 13), (-2, 15, 13)], .44, t.black)
    for length, a in [(15, -1.18), (22, .81)]:
        B(q, length*.38*sin(a), -length*.38*cos(a), 14, 1.6, length*1.22, 1, t.black, .48, a)
    C(q, 0, 0, 14, 2.3, 1.4, case, .6)
    B(q, 0, -33, 6, 8, 10, 8, case, 2)
    ring(q, 0, -40, 6, 8, 1.6, case)
    for i in range(34):
        a = i*.14
        link = G(p, -28 + 38*(1-cos(a)), -19 - 33*sin(a) - .9*i, 2, a-pi/2)
        link.scale.y = .54 if i % 2 else .88
        ring(link, 0, 0, 0, 3.4, 1.1, t.gold)


def notes(p):
    q = G(p, 0, 0, 0, -.32)
    # Keep the face and wrapper in proportion to a 15.6 by 6.6 cm bill.
    q.scale.y = (150 * 6.6 / 15.6) / 65
    paper = M('b9bc91', grit=95)
    ink, cream = M('234535'), M('ebe4bd')
    for i in range(12):
        B(q, .9*sin(i*4), 0, i*1.6+.8, 150, 65, 1.6, paper, .52, .035*sin(i*2))
    face = G(q, 0, 0, 19.5)
    B(face, 0, 0, 0, 150, 65, .7, 'd8d9b5', .28)
    for inset, width in [(0, 1), (3, .43), (6, .47)]:
        u, v = 70-inset, 28-inset
        P(face, [(-u, -v, .5), (u, -v, .5), (u, v, .5), (-u, v, .5)], width, ink, True)
    for sign in (-1, 1):
        for y in (-21, 21):
            x = 60*sign
            B(face, x, y, 1, 18, 12, .6, ink, .28)
            T(face, x, y, 1.5, '50', 10, cream)
        for i in range(16):
            a = i*tau/16
            ring(face, 39*sign + 8*cos(a), 8*sin(a), .65, 4, .62, ink)
        C(face, 39*sign, 0, .65, 8, .6, ink)
        T(face, 39*sign, 0, 1.5, '50', 9, cream)
        for y in (-18, 18):
            T(face, 33*sign, y, 1, 'B 08712', 5, ink)
    C(face, 0, 0, 1, 21, .62, ink)
    ring(face, 0, 0, 1.65, 19, .42, cream)
    B(q, -5, 0, 11, 29, 68, 22, M('ddbc82', grit=58), 1)
    for x in (-16, 6):
        B(q, x, 0, 22, 2.5, 67, .6, '984234', .28)
    T(q, -5, 0, 22.2, 'CASH', 8, '753929', pi/2)


def ashtray(p):
    ceramic = M('2e3837', .23, .24)
    bronze = M('966a3b', .32, .79, grit=80)
    lathe(p, -5, 0, 0, [(0, 0), (49, 0), (55, 4), (62, 18), (62, 21), (60, 24),
                        (50, 24), (47, 21), (42, 8), (40, 6), (0, 6)], bronze, 96)
    C(p, -5, 0, 6, 42, 2, ceramic, .9)
    for r in (50, 59):
        ring(p, -5, 0, 24, r, .8, t.gold)
    rng = Random(33)
    for _ in range(56):
        x, y = rng.gauss(-13, 7), rng.gauss(8, 6)
        B(p, x, y, 9, 3, rng.uniform(1, 4), 2, rng.choice(('29221d', '968c7f', '52473f')), .6, x)
    cigar = G(p, 15, -10, 27, -.56)
    # 14 cm long, 1.7 cm gauge on the 14.5 cm dish.
    cigar.scale = (1, .73, .73)
    cigar.rotation_euler.y = -.16
    axis = G(cigar)
    axis.rotation_euler.y = pi/2
    leaf = M('71381f', .47, grit=68)
    lathe(axis, 0, 0, 0, [(0, -59), (9, -59), (10, -51), (10, 48), (9, 54), (7, 57), (0, 58)], leaf)
    for x in range(-46, 43, 14):
        P(axis, [(10*cos(i/6), 10*sin(i/6), x+i*.26) for i in range(39)], .31, '492117')
    C(axis, 0, 0, -62, 9.8, 7, M('908377', grit=50), 1)
    C(axis, 0, 0, -56, 10, 1.6, 'b24b22')
    C(axis, 0, 0, 19, 10.6, 17, t.gold, .55)
    C(axis, 0, 0, 21, 10.9, 13, '771d1a')
    C(cigar, 27, 0, 10, 7, 1, t.gold)
    C(cigar, 27, 0, 11, 5, .6, '491617')
    T(cigar, 27, 0, 12, 'R', 7, t.cream)


def feather(path, size, widths):
    # The catcher extends beyond each cutout. Fade the last few pixels of
    # penumbra to zero so there are no cut lines on lighter writing surfaces.
    image = bpy.data.images.load(str(path))
    pixels = np.empty(len(image.pixels), dtype=np.float32)
    image.pixels.foreach_get(pixels)
    alpha = pixels.reshape(2*size, -1, 4)[:, :, 3]
    distance = np.abs(np.arange(2*size) + .5 - size)
    for i, half in enumerate(widths):
        edge = np.minimum(2*half - distance, (size - distance)[:, None])
        width = 10 if half == 32 else 24
        alpha[:, i*2*size:(i+1)*2*size] *= np.clip((edge-2)/width, 0, 1)
    image.pixels.foreach_set(pixels)
    image.save()


def render(folder, name, models):
    objects, widths = zip(*models)
    size = 208
    scene = desk_rig(size * len(objects), size)
    t.prepare()
    scene.render.resolution_percentage = 200
    scene.render.film_transparent = True
    scene.render.image_settings.color_mode = 'RGBA'
    scene.cycles.samples = 32
    B(None, 0, 0, -2, 160 + size*len(objects), 300, 4, '345444').is_shadow_catcher = True
    for i, model in enumerate(objects):
        model(G(None, (i-len(objects)//2)*size))
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / name
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    feather(path, size, widths)
    kit.motor.remove_stamps(path)


if __name__ == '__main__':
    from office.desk_clutter import CLUTTER
    from office.desk_extras import EXTRAS
    folder = Path(sys.argv[sys.argv.index('--')+1]).resolve() / '800'
    render(folder, 'desk-props.png', [(coffee, 96), (pen, 32), (timepiece, 68), (notes, 98), (ashtray, 96)])
    render(folder, 'desk-clutter.png', CLUTTER)
    render(folder, 'desk-extras.png', EXTRAS)
