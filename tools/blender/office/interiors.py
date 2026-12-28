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


EYE = 2.25           # the height of the lens over the strongroom floor, in metres
FAR = 660            # and how far it stands from the origin, in centimetres


def deposit_boxes(x0, x1, y, top):
    """A wall of grey steel boxes: one column of tall doors, then ten rows of six small ones."""
    case, door, dull = M('30332f', .5, .3), M('5a5e59', .52, .28, grit=40), M('7d827b', .4, .5)
    B(None, (x0+x1)/2, y-8, top/2, x1-x0, 14, top, case)
    wide = .235*(x1-x0)

    def box(x, z, w, h, knob):
        B(None, x, y, z, w-1.5, 3, h-1.5, door, .5)
        B(None, x, y+1.7, z, w-4.6, .5, h-4.6, case, .2)
        B(None, x, y+2, z, w-5.2, .5, h-5.2, door, .2)
        B(None, x, y+2.6, z+.08*h, knob, .9, .45*knob, dull, .2)
    for k in range(5):
        h = (top-6)/5
        box(x0+wide/2, 4+h*(k+.5), wide, h, 5)
    w, h = (x1-x0-wide)/6, (top-6)/10
    for row in range(10):
        for col in range(6):
            box(x0+wide+w*(col+.5), 4+h*(row+.5), w, h, 3.4)


def vault():
    """Through the open door of a strongroom: bars running back along the left, a steel table before them, boxes at the
    end and a barrow of ingots in the pool of one green lamp."""
    kit.camera((0, -FAR/100, EYE), (0, 0, EYE), 40)
    # A level lens keeps the bars upright; the plate is shifted to look down into the room.
    bpy.context.scene.camera.data.shift_y = -.24
    bpy.context.scene.cycles.samples = 40

    def deep(d):
        return FAR - 100*d
    iron, edge = M('17211c', .6, .3, grit=26), M('3c5a3c', .5, .2, grit=30)
    dark = M('070908', .8, .1, grit=20)
    # The steel front, one plate to each side of the opening, and the stepped frame round it.
    left, right, sill, head = -92, 97, 18, 187
    front = deep(4.4)
    for x0, x1, z0, z1 in ((-420, left-8, -60, 420), (right+8, 420, -60, 420), (left-8, right+8, -60, sill-4), (left-8, right+8, head+10, 420)):
        B(None, (x0+x1)/2, front, (z0+z1)/2, x1-x0, 20, z1-z0, dark)
    for x, m in ((left-5, M('6f5a52', .5, .2)), (right+5, edge)):
        B(None, x, front+2, (sill+head)/2, 10, 26, head-sill+18, m, 1.5)
    B(None, (left+right)/2, front+2, sill-4, right-left+20, 30, 9, edge, 2)
    B(None, (left+right)/2, front+5, head+7, right-left+24, 28, 16, iron, 1.5)
    # The door has swung towards us on its left hinges and shows its bolt work.
    leaf = M('26382a', .62, .15, grit=24)
    door = G(None, -103, deep(4.3), 0, 2.09)
    B(door, 62, 0, 106, 120, 18, 200, leaf, 3)
    B(door, 62, -10, 106, 104, 4, 178, M('1f3024', .62, .15, grit=30), 2)
    steel, bare = M('22262a', .4, .5), M('6a5550', .5, .3)
    hub = G(door, 72, -13, 110)
    hub.rotation_euler.x = -pi/2
    C(hub, 0, 0, -3, 16, 4, bare, 1)
    ring(hub, 0, 0, 5, 22, 1.7, steel)
    C(hub, 0, 0, 0, 9, 10, steel, 2)
    for i in range(6):
        a = i*tau/6 + .5
        P(hub, [(0, 0, 6), (35*cos(a), 35*sin(a), 6)], 1.1, steel)
    for x in (106, 88):
        P(door, [(x, -13, 62), (x, -13, 160)], 1.6, steel)
    # Inside: boards running away from us, brick at the end and down the left.
    boards = [M(c, .42, 0, grit=12) for c in ('d08c60', 'b8744c', 'c68054', 'a86842')]
    for i in range(22):
        B(None, -176+16*i, deep(5.4), 2, 15.6, 210, 4, boards[(5*i+i//3) % 4], .4)
    wall = deep(6.0)
    brick = [M(c, .8, 0, grit=20) for c in ('54444f', '4a3c47', '5e4c55', '514350')]
    B(None, 0, wall-12, 160, 500, 10, 340, '2d2530')
    for row in range(26):
        for col in range(17):
            B(None, -200+25*col+12.5*(row % 2), wall-6, 8+10.6*row, 24, 4, 9.8, brick[(3*row+5*col+row*col) % 4], .5)
    for x in (-150, 160):
        B(None, x, deep(5.3), 160, 10, 220, 340, '332b34')
    deposit_boxes(17, 126, wall+8, 138)
    rail = M('857f86', .35, .7)
    # The pen: a close row of bars going back, then its gate, ajar.
    (x0, d0), (x1, d1) = (-112, 4.85), (-61, 5.92)
    for k in range(15):
        t_ = k/14
        P(None, [(x0+(x1-x0)*t_, deep(d0+(d1-d0)*t_), 4), (x0+(x1-x0)*t_, deep(d0+(d1-d0)*t_), 260)], 1.05, rail)
    for z in (90, 225):
        P(None, [(x0, deep(d0), z), (x1, deep(d1), z)], 1.3, rail)
    for k in range(4):
        P(None, [(-51+8.5*k, deep(5.90-.03*k), 4), (-51+8.5*k, deep(5.90-.03*k), 260)], 1.0, rail)
    P(None, [(-54, deep(5.88), 90), (-24, deep(5.79), 90)], 1.2, rail)
    # The table stands nearest to us, turned a little out of square.
    table = G(None, -40, deep(5.42), 4, .24)
    top = grained_steel()
    B(table, 0, 0, 49, 88, 74, 5, top, 1)
    under = M('262c33', .5, .3)
    B(table, 0, 0, 43.5, 82, 68, 8, under, .6)
    for x in (-39, 39):
        for y in (-32, 32):
            B(table, x, y, 20, 6.5, 6.5, 41, under, .6)
    barrow = G(None, 74, deep(5.12), 4, .22)
    B(barrow, 0, 0, 17, 66, 38, 4, '8a5a2a', 1)
    for x, y in ((-24, 20), (24, 20), (-24, -20), (24, -20)):
        axis = G(barrow, x, y, 9)
        axis.rotation_euler.x = pi/2
        C(axis, 0, 0, -2.5, 9, 5, t.black, 1.5, 40)
        C(axis, 0, 0, 2 if y > 0 else -4, 4, 2, M('8d8d88', .4, .6), .6, 24)
    P(barrow, [(33, -14, 18), (40, -14, 66), (40, 14, 66), (33, 14, 18)], 1.4, rail)
    gold = M('9a7448', .45, .35)
    for layer, count in enumerate((3, 2)):
        for i in range(count):
            for j in (-1, 1):
                B(barrow, (i-(count-1)/2)*19-4, 9*j, 23.5+8.5*layer, 17, 16.5, 8, gold, 2, .06*(i-j))
    # On the end wall a blue meter box, its switch and the conduit.
    B(None, -10, wall, 101, 22, 8, 28, M('5f86a6', .5), 1)
    P(None, [(4, wall+2, 5), (4, wall+2, 260)], 1.1, M('5c6a7c', .4, .5))
    B(None, 4, wall+3, 104, 6, 6, 11, M('a9b4bd', .4, .3), 1)
    # Outside again: the ledge below, two conduits and a lamp nobody has lit.
    B(None, 0, deep(3.9), 5, 900, 20, 5, M('47566a', .7, .1), 1)
    for x, w in ((136, 1.6), (166, 3), (173, 1.6)):
        P(None, [(x, front+16, 6), (x, front+16, 420)], w, M('2e363d', .4, .5))
    B(None, 136, front+18, 118, 7, 9, 26, M('39434b', .4, .5), 1.5)
    shade = G(None, -26, deep(3.6), 264)
    lathe(shade, 0, 0, 0, [(58, 0), (56, 3), (24, 20), (0, 23)], M('1e2222', .4, .3))
    C(shade, 0, 0, 3, 6, 5, M('fff6e4', light=5), 2)
    lamp = G(None, 27, deep(5.6), 158)
    C(lamp, 0, 0, 14, .8, 160, t.black)
    lathe(lamp, 0, 0, 0, [(25, 0), (24, 2), (10, 10), (6, 15), (0, 15)], M('1c4a30', .35, .2))
    # The bulb is hidden in its shade; what shows is the pool on the boards under the barrow.
    kit.light((.27, -1.0, 1.53), 34, (1, .80, .60), .05, (.42, -1.3, 0), 1.9)
    kit.light((.35, -1.2, 1.7), 115, (1, .80, .60), .06, (.45, -1.6, .1), 1.2)
    # The cold half of the room: the table and the bars.
    area((-.5, -1.1, 2.6), (-.45, -1.2, .5), 9, (.74, .76, 1), .8)
    area((.3, -1.95, 2.0), (.4, -.6, .8), 9, (.88, .80, 1), .7)
    # Barely enough outside to find the wheel, the sill and the ledge.
    area((-.2, -5.0, 1.2), (-1.4, -2.6, .7), 48, (.74, .92, .60), .9)
    area((0, -2.9, 2.0), (0, -2.2, .15), 11, (.74, .95, .66), .5)
    area((2.6, -5, .9), (1.2, -2.6, .1), 14, (.55, .70, 1), 1)


def grained_steel():
    from office.settings import grained
    return grained('8ea6b8', '46596c', 12, (1, 1, 1), .42, contrast=(.3, .7))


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
