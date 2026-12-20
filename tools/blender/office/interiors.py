# SPDX-License-Identifier: GPL-3.0-or-later
"""Blender stills for the organiser. Use the same scale, materials and lights as the office."""
import sys
from math import pi
from pathlib import Path
from random import Random

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from office import props as t
from office.props import B, C, G, M, P, area, kit, lathe, ring


def drawers(parent, columns):
    steel = M('75818a', .38, .62)
    face = M('48515b', .42, .43)
    width = 42 * columns
    B(parent, 0, -6, 169, width + 15, 11, 340, t.black)
    for x in (-width/2-4, width/2+4):
        B(parent, x, 3, 170, 8, 7, 341, steel, .7)
        B(parent, x, 7, 170, 2, 1, 335, t.bronze)
    for z in (9, 330):
        B(parent, 0, 3, z, width + 18, 14, 17, face, 1)
        B(parent, 0, 10, z, width + 16, 2, 3, t.gold, .4)
    for row in range(11):
        for col in range(columns):
            x, z = 42*(col-(columns-1)/2), 30+28*row
            B(parent, x, 1, z, 41, 3, 27, steel, .7)
            B(parent, x, 2.6, z, 39, .6, 25, face, .25)
            B(parent, x, 3, z+1, 16, 1, 6, t.gold, .3)
            B(parent, x-2, 3.6, z+1, 8, .2, 3, t.cream)
            B(parent, x+5, 3.65, z+1, 1.5, .25, 3.1, t.black)
            B(parent, x-17, 3.6, z, 2, 2, 13, steel)


def vault():
    kit.camera((0, -5.7, 2.15), (0, 0, 1.48), 38)
    # The room is open to the camera, with box walls on three sides.
    drawers(G(None, 0, -325), 12)
    for side in (-1, 1):
        drawers(G(None, side*260, -25, 0, side*pi/2), 14)
    B(None, 0, 0, 349, 590, 850, 19, '302c2a')
    for i in range(23):
        for j in range(-2, 3):
            B(None, (i-11)*24, j*215+43*(i%5)-86, -5, 214.6, 23.7, 10, t.walnut, .32, pi/2)
    B(None, 0, 35, .1, 305, 247, .6, M('601b19', .8, 0, 0, 110))
    for w in (141, 146):
        P(None, [(-w, 148, .6), (w, 148, .6), (w, -78, .6), (-w, -78, .6)], .65, 'c5964f', True)
    # Near edge of the console, behind the three independent controls.
    B(None, 0, 320, 90, 320, 6, 54, t.walnut, 1)
    B(None, 0, 324, 98, 320, 3, 34, '272224', .6)
    B(None, 0, 324, 116, 320, 3, 1.2, t.gold, .35)
    # A green writing table, turned legs and brass ferrules.
    desk = G(None, -14, 4)
    for x in (-97, 97):
        for y in (-37, 37):
            lathe(desk, x, y, 0, [(6, 2), (5, 11), (7, 44), (9, 49), (7, 54), (7, 72)], t.walnut)
            C(desk, x, y, 1, 6.2, 9, t.gold, .4)
            C(desk, x, y, 49, 9, 2, t.gold)
    B(desk, 0, 0, 70, 210, 86, 15, t.walnut, 1)
    for x in (-69, 0, 69):
        B(desk, x, 44, 70, 66, 2, 12, t.walnut, .8)
        B(desk, x, 46, 70, 11, 3, 2, t.gold, .7)
    B(desk, 0, 0, 80, 225, 100, 7, t.walnut, 1.6)
    B(desk, 0, 0, 80, 225.5, 100.5, 1, t.bronze)
    B(desk, 0, 0, 83.6, 207, 85, .8, '194039')
    for x, y, n, angle in [(53, 10, 3, -.12), (12, 7, 2, .26), (29, -21, 1, .1)]:
        stack = G(desk, x, y, 84, angle)
        stack.scale = (.31,)*3
        for height in range(n):
            t.cash(stack, 0, 0, -.1*height, 16*height)
    letter = G(desk, -53, 8, 84, -.14)
    B(letter, 0, 0, .25, 52, 32, .5, t.cream)
    P(letter, [(-26, -16, .55), (0, 3, .55), (26, -16, .55)], .35, '9c794d')
    C(letter, 0, 3, .6, 4.4, 1.5, 'af2115', .5)
    # Hanging enamel shade with a hot, recessed opal bulb.
    lamp = G(None, -12, 7, 224)
    C(lamp, 0, 0, 31, 1.2, 160, t.black)
    C(lamp, 0, 0, 110, 12, 6, t.bronze, 1)
    C(lamp, 0, 0, 24, 9, 14, t.bronze, 1.2)
    lathe(lamp, 0, 0, 0, [(43, 0), (42, 3), (19, 22), (17, 26), (0, 26)], M('174039', .2, .4))
    for z, r in [(0, 43), (24, 18), (32, 9)]:
        ring(lamp, 0, 0, z, r, 1.5, t.gold)
    lathe(lamp, 0, 0, 0, [(0, -10), (7, -8), (11, -3), (12, 7), (0, 8)], M('ffdfae', light=6))
    area((-.12, -.07, 2.11), (0, 0, .75), 165, (1, .72, .39), .62)
    area((-1.6, -2.85, 2.96), (1.4, 1.5, 1.1), 215, (.62, .79, 1), 2.2)
    area((1.6, .76, 3.24), (-1, 2.8, 1.4), 125, (1, .75, .46), 1.6)
    area((1.1, -2.9, 1.5), (-1.9, 1.9, 1.3), 62, (1, .67, .4), 1.6)


def skyline():
    rng = Random(66)
    kit.camera((1, -11, 1.35), (0, 0, 2.19), 36)
    # Dusk behind the towers, warm on the river horizon.
    for i in range(100):
        k = i/99
        rgb = bytes(round(a+(b-a)*k) for a, b in zip((255, 158, 77), (50, 64, 114)))
        B(None, 0, -1000, i*13-200, 3200, 10, 13, M(rgb.hex(), light=1.45))
    B(None, 0, 0, -5, 3000, 2900, 10, M('27425d', .23, .42, 0, 13))
    for y, count in [(-465, 17), (-154, 13), (0, 11)]:
        for i in range(count):
            x = (i-count//2)*105
            n = rng.randint(4, 12) if y else rng.randint(3, 7)
            if y == -154 and i in (4, 7, 10):
                n = {4:17, 7:20, 10:14}[i]
            ob = G(None, x, y, 0, rng.uniform(-.32, -.09))
            stone = rng.choice(('273348', '6a4d3a', '40444a', '958064'))
            B(ob, 0, 0, 10*n, 89, 98, 20*n, stone)
            for k in range(2, n):
                for c in range(5):
                    if rng.random() < .48:
                        B(ob, (c-2)*16, 50, 20*k+6, 7, 2, 10, M('ffbf63', light=2.7))
            if n > 12:
                for j in range(3):
                    B(ob, 0, 0, 20*n+14+j*23, 74-18*j, 74-18*j, 29, stone)
                    B(ob, 0, 0, 20*n+26+j*23, 76-18*j, 76-18*j, 4, M('ffcd76', light=2))
                C(ob, 0, 0, 20*n+73, 2, 41, t.gold)
                for j in range(-2, 3):
                    B(ob, 16*j+8, 50, 10*n, 3, 3, 20*n, 'bc935d')
    B(None, 0, 86, 9, 1700, 56, 18, '262434')
    for x in range(-600, 600, 63):
        C(None, x, 104, 16, 1.8, 25, t.black)
        C(None, x, 104, 41, 3.5, 6, M('ffe2a2', light=8))
    area((-4, -4, 6), (0, 0, 2), 440, (1, .65, .34), 3)


def arrow(parent, x, y, z, width, tone, angle=0):
    p = G(parent, x, y, z, angle)
    p.scale = (width/72,)*3
    outline = [(-16, 40), (-16, -4), (-36, -4), (0, -42), (36, -4), (16, -4), (16, 40)]
    points = [(a, b, c) for c in (0, 6) for a, b in outline]
    faces = [tuple(range(7)), tuple(reversed(range(7, 14)))]
    faces.extend((i, i+7, (i+1)%7+7, (i+1)%7) for i in range(7))
    ob = t.mesh(p, points, faces, tone)
    bevel = ob.modifiers.new('Rounded lacquer', 'BEVEL')
    bevel.width, bevel.segments = .019, 4


def trophy():
    B(None, 0, 0, 2, 73, 115, 4, t.gold, 1)
    B(None, 0, 0, 4, 68, 110, 3, '194b41', .8)
    g = G(None, 0, 0, 24)
    g.rotation_euler.x = -pi/2
    B(g, 0, 0, -39, 44, 29, 12, t.walnut, 1.2)
    B(g, 0, 0, -45, 49, 33, 4, t.black, .7)
    B(g, 0, 15, -39, 28, 1, 7, t.gold, .6)
    lathe(g, 0, 0, 0, [(0,-34),(19,-34),(18,-30),(10,-27),(4,-21),(3,-9),(8,-5),
                         (16,3),(20,12),(21,31),(23,34),(20,34),(18,14),(15,6),(0,-4)], t.gold)
    for h, r in [(-32, 18), (-10, 5), (30, 21), (34, 22)]:
        ring(g, 0, 0, h, r, 1.35, t.gold)
    for s in (-1, 1):
        P(g, [(s*x, 0, z) for x,z in [(19,24),(26,29),(32,28),(33,19),(29,10),(14,0)]], 2, t.gold)
    area((0, 1.3, 1.1), (0, 0, .4), 54, (1, .82, .49), .58)


def controls(name):
    w, h = {'trophy': (83, 125), 'deposit': (87, 217), 'withdraw': (87, 217)}.get(name, (188, 57))
    kit.camera((0, -.001, 6), (0, 0, 0), 45)
    cam = bpy.context.scene.camera.data
    cam.type = 'ORTHO'
    cam.ortho_scale = max(w, h)/100
    area((-1.15, .94, 1.93), (0, 0, 0), 81, (1, .8, .56), 1.45)
    area((1.3, -.4, 1.22), (0, 0, 0), 41, (.62, .8, 1), 1.05)
    B(None, 0, 0, -6, w+2, h+2, 12, t.walnut, 2)
    B(None, 0, 0, 0, w-6, h-6, 3, t.bronze, 1)
    B(None, 0, 0, 1, w-9, h-9, 3, '222129', 1)
    if name == 'trophy':
        trophy()
    elif name in ('deposit', 'withdraw'):
        for i in range(4):
            pile = G(None, 0, -76+51*i, 3, .08*(-1)**i)
            pile.scale = (.55,)*3
            t.cash(pile, 0, 0, 0)
        arrow(None, 0, 0, 14, 73, t.gold, 0 if name == 'deposit' else pi)
        arrow(None, 0, 0, 21, 65, M('d52014', .25), 0 if name == 'deposit' else pi)
    elif name == 'exit':
        B(None, 0, 0, 3, 171, 41, 3, M('225554', .31, .22), 1)
        for x in (-68, 68):
            C(None, x, 0, 5, 9, 3, t.gold, 1)
            C(None, x, 0, 8, 5, 1, t.bronze)
        g = G(None)
        g.scale.x = 2.4
        arrow(g, 0, 0, 5, 34, t.cream, pi/2)
    elif name == 'note':
        for i in range(16):
            x = -82.5+11*i
            B(None, x, 3, 5, 10.7, 41, 6, t.cream, .9)
            if i%7 not in (2,6) and i < 15:
                B(None, x+5.5, -6, 12, 7, 29, 8, t.black, .9)
        B(None, 0, -21, 10, 178, 5, 5, '8a2119')
    elif name == 'disc':
        sheet = G(None, -52, 1, 3, -.14)
        B(sheet, 0, 0, 0, 66, 39, 1, t.cream)
        for y in (-12, 4):
            for i in range(5):
                B(sheet, 0, y+2*i, .6, 62, .5, .2, '30201e')
            for x in range(-26, 24, 9):
                C(sheet, x, y+x%7, .8, 1.7, .2, t.black)
                B(sheet, x+1, y+x%7-3, .8, .7, 6, .2, t.black)
        for i, x in enumerate((-12, 17, 46)):
            z = 5+4*i
            C(None, x, 16, z, 37, 2, t.black, .5)
            for r in range(15, 36, 2):
                ring(None, x, 16, z+2, r, .29, M('383740', .23, .48))
            C(None, x, 16, z+2, 13, 1, ('92251e','cb872e','a62919')[i])
            ring(None, x, 16, z+3, 10, .45, t.gold)
            C(None, x, 16, z+3, 2, .5, t.black)
    else:
        raise ValueError(name)
    return w*3, h*3


def render(out, name):
    scene = kit.rig()
    scene.world.color = (.12, .16, .23)
    t.prepare()
    if name == 'vault':
        size = 693, 529
        vault()
    elif name == 'city':
        size = 512, 240
        skyline()
    else:
        size = controls(name)
    scene.render.resolution_x, scene.render.resolution_y = size
    path = out / ('book-' + name + '.png')
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    kit.motor.remove_stamps(path)


if __name__ == '__main__':
    folder, *names = sys.argv[sys.argv.index('--')+1:]
    folder = Path(folder).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    for name in names or ('vault', 'city', 'trophy', 'deposit', 'withdraw', 'exit', 'note', 'disc'):
        render(folder, name)
