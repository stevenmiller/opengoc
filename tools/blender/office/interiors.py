# SPDX-License-Identifier: GPL-3.0-or-later
"""Blender stills for the organiser. Use the same scale, materials and lights as the office."""
import sys
from math import cos, pi, sin, tau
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
    """Look through the open door of a strongroom: bars, a steel table and a barrow of ingots under one green lamp."""
    kit.camera((-.42, -6.6, 1.98), (-.24, 0, 1.22), 40)
    iron, edge = M('1d2a26', .5, .45, grit=26), M('33493a', .42, .4)
    dark = M('12171c', .6, .3, grit=20)
    # The steel front, one plate to each side of the opening.
    left, right, sill, head = -118, 142, 12, 218
    for x0, x1, z0, z1 in ((-420, left, -60, 420), (right, 420, -60, 420), (left, right, -60, sill), (left, right, head, 420)):
        B(None, (x0+x1)/2, 210, (z0+z1)/2, x1-x0, 26, z1-z0, dark)
    for k, m in ((0, edge), (9, iron)):
        for x in (left+k/2, right-k/2):
            B(None, x, 226-3*k, (sill+head)/2, 9, 18, head-sill, m, 1.5)
        for z in (sill+k/2, head-k/2):
            B(None, (left+right)/2, 226-3*k, z, right-left, 18, 9, m, 1.5)
    for x in (left-22, right+22):
        for z in range(sill, head+1, 38):
            axis = G(None, x, 225, z)
            axis.rotation_euler.x = pi/2
            C(axis, 0, 0, 0, 3.4, 4, iron, 1, 20)
    for z in (74, 186):     # the catches on the closing side
        B(None, right+34, 229, z, 26, 16, 30, iron, 3)
    # The door has swung towards us on its left hinges and shows its bolt work.
    door = G(None, left-12, 226, 0, 2.52)
    B(door, 74, 0, 129, 148, 24, 196, M('26402f', .55, .2, grit=24), 4)
    B(door, 74, -14, 129, 126, 6, 172, M('203326', .55, .2, grit=30), 3)
    hub = G(door, 78, -20, 128)
    hub.rotation_euler.x = -pi/2
    steel = M('6c7378', .3, .7)
    ring(hub, 0, 0, 8, 36, 2.6, steel)
    C(hub, 0, 0, 0, 13, 14, steel, 3)
    for i in range(6):
        a = i*tau/6 + .3
        P(hub, [(0, 0, 8), (46*cos(a), 46*sin(a), 8)], 2.2, steel)
        C(hub, 47*cos(a), 47*sin(a), 5, 4.2, 6, steel, 2, 24)
    for z in (62, 96, 160, 194):
        P(door, [(116, -20, z), (158, -20, z)], 4, steel)
    # Inside: boards, a brick back wall, the deposit boxes and a barred pen.
    for i in range(15):
        B(None, -140+20*i, 20, 7, 19.4, 400, 4, ('8a4a20', '6e3515', '9a5a2a')[i % 3], .4)
    B(None, 0, -190, 190, 640, 10, 420, '3a3248')
    for row in range(17):
        for col in range(15):
            B(None, -190+27*col+13*(row % 2), -184, 22+15*row, 25.4, 4, 13.2, ('54475c', '4a3f52', '5f4d5c')[(3*row+col) % 3], .6)
    boxes = G(None, 92, -172, 12)
    boxes.scale = (.62, .62, .62)
    drawers(boxes, 6)
    for x in (-196, 210):
        B(None, x, 0, 190, 10, 400, 420, '2a2836')
    rail = M('8b8794', .3, .8)
    for x in range(-100, 4, 13):
        P(None, [(x, 96, 10), (x, 96, 260)], 1.5, rail)
    for k in range(7):          # the gate of the pen stands open into the room
        P(None, [(2+3*k, 96-22*k, 10), (2+3*k, 96-22*k, 260)], 1.4, rail)
    for z in (30, 128, 214):
        P(None, [(-108, 96, z), (0, 96, z), (22, -38, z)], 1.6, rail)
    table = G(None, -46, 10, 12)
    top = M('6f8fa6', .3, .25)
    B(table, 0, 0, 69, 118, 76, 6, top, 1.5)
    B(table, 0, 0, 62, 108, 66, 10, '35424e', 1)
    for x in (-50, 50):
        for y in (-30, 30):
            B(table, x, y, 30, 8, 8, 62, '35424e', 1)
    barrow = G(None, 84, 118, 9, -.14)
    B(barrow, 0, 0, 18, 78, 42, 5, 'a3621f', 1)
    for x in (-28, 28):
        axis = G(barrow, x, 24, 10)
        axis.rotation_euler.x = pi/2
        C(axis, 0, 0, -3, 10, 6, t.black, 2, 40)
        C(axis, 0, 0, 3, 4, 2, t.bronze, .6, 24)
    P(barrow, [(40, -14, 20), (52, -14, 62), (52, 14, 62), (40, 14, 20)], 1.8, rail)
    gold = M('b87a2a', .3, .75)
    for layer, count in enumerate((4, 3, 2)):
        for i in range(count):
            bar = B(barrow, (i-(count-1)/2)*17, 0, 25+9.4*layer, 15, 36, 8.6, gold, 2)
            bar.scale.x = 1
    # Outside again: the ledge below, two conduits and their junction box.
    B(None, 0, 250, -6, 900, 50, 12, M('55636d', .4, .4), 2)
    for x, w in ((186, 3), (232, 5), (241, 3)):
        P(None, [(x, 236, 6), (x, 236, 420)], w*.6, M('4b565d', .3, .6))
    B(None, 234, 240, 150, 22, 14, 46, M('46535c', .4, .5), 3)
    B(None, 186, 238, 146, 9, 10, 18, M('7b868c', .3, .6), 1.5)
    shade = G(None, -40, 250, 306)
    lathe(shade, 0, 0, 0, [(74, 0), (72, 4), (30, 26), (0, 30)], M('2a3030', .3, .4))
    C(shade, 0, 0, -4, 10, 6, M('fff6e4', light=5), 3)
    lamp = G(None, 26, -40, 196)
    C(lamp, 0, 0, 20, 1, 160, t.black)
    lathe(lamp, 0, 0, 0, [(34, 0), (33, 3), (14, 17), (9, 24), (0, 24)], M('1d6a43', .25, .3))
    lathe(lamp, 0, 0, 0, [(0, -5), (6, -4), (8, 2), (0, 5)], M('ffe2ae', light=7))
    kit.light((.26, .40, 1.86), 60, (1, .72, .42), .12)
    area((-.4, -.4, 2.3), (-.4, -.1, .6), 26, (.62, .70, 1), .9)
    area((1.0, -1.2, 2.0), (.8, -.7, .3), 30, (1, .62, .30), .5)
    # Barely enough on the outside to find the wheel and the frame.
    area((-.6, -5.0, 3.2), (-1.9, -2.6, 1.1), 74, (.50, .78, .74), 1.8)
    area((2.8, -4.6, 2.2), (1.6, -2.1, 1.1), 26, (.60, .68, 1), 1.4)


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
