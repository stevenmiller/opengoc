# SPDX-License-Identifier: GPL-3.0-or-later
"""Small narrative inserts for the book, legal folder and a shared business window."""
import sys
from math import pi
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from office import props as t
from office.props import B, C, G, M, P, area, kit, lathe
from office.render import envelope, writing


def informant():
    kit.camera((0, -4.9, 2.2), (0, 0, 1.35), 44)
    B(None, 0, -142, 150, 650, 8, 330, '372820')
    B(None, -95, -134, 141, 204, 4, 153, M('b4ccd9', light=1.5))
    for i in range(10):
        B(None, -95, -130, 65+i*17, 208, 7, 12, '32251f')
    B(None, 0, 10, 73, 414, 110, 9, t.walnut, 3)
    letter = G(None, 4, 36, 78, -.12)
    letter.scale = (.64,)*3
    envelope(letter, 0, 0, 0)
    for side, coat in [(-1, '23313c'), (1, '593625')]:
        man = G(None, 124*side, -22, 0)
        B(man, 0, 0, 104, 93, 71, 95, coat, 28)
        head = G(man, -16*side, 0, 145)
        head.rotation_euler.y = -side*.21
        lathe(head, 0, 0, 0, [(12, 0), (23, 6), (32, 41), (26, 64), (0, 72)], '794932')
        B(head, -29*side, 0, 27, 15, 19, 14, 'b07552', 5)
        B(head, 14*side, 0, 37, 36, 60, 56, t.black, 15)
        C(head, 0, 0, 42, 51, 5, coat, 2)
        C(head, 0, 0, 46, 34, 32, coat, 5)
        C(head, 0, 0, 47, 35, 9, t.black, 1)
        P(man, [(0, 14, 132), (-12*side, 49, 97), (-65*side, 57, 96)], 16, coat)
        B(man, -70*side, 58, 96, 14, 26, 24, t.cream, 3)
        B(man, -87*side, 58, 90, 30, 21, 15, 'ad6742', 7)
    area((-.23, -.27, 2.22), (0, -.4, .75), 55, (1, .64, .34), .68)
    area((-1.35, 1.1, 2), (0, 0, 1.4), 145, (.38, .7, 1), 1.25)
    return 512, 240


def frontage():
    kit.camera((1.8, -6.1, 2.56), (0, 0, 1.42), 53)
    B(None, 0, -12, 167, 600, 20, 451, '673728')
    for row in range(18):
        for j in range(-6, 7):
            B(None, 44*j + 22*(row%2), -2, row*21, 42, 5, 19, '955037', .75)
    for x in (-117, 117):
        B(None, x, 11, 144, 23, 36, 288, 'bfa785', 2)
    B(None, 0, 5, 114, 205, 13, 228, '162021')
    for x in (-47, 47):
        B(None, x, 14, 107, 89, 7, 208, '344641', 2)
        B(None, x, 19, 132, 75, 5, 118, t.black, 2)
        for i in (-1, 1):
            for j in range(3):
                B(None, x+17*i, 22, 96+35*j, 30, 3, 30, M('ffc574', light=1.2))
        B(None, x, 19, 39, 67, 3, 44, '1e302e', 1)
        B(None, x*.22, 27, 85, 5, 7, 34, t.gold, 2)
    B(None, 0, 21, 250, 290, 68, 16, '274036', 2)
    B(None, 0, 53, 243, 290, 7, 6, t.bronze)
    B(None, 0, 24, -7, 324, 91, 14, 'b0a898', 2)
    B(None, 0, 43, -21, 350, 129, 15, '868079', 2)
    B(None, 0, 0, -35, 850, 800, 16, '54545a')
    area((-2.8, -2.4, 4.7), (0, 0, 1.2), 540, (1, .83, .61), 2.5)
    area((2.1, -2.3, 2), (0, 0, 1.2), 142, (.59, .77, 1), 1.5)
    return 256, 256


def vacant():
    kit.camera((.76, -4.5, 2.6), (0, 0, 1.2), 59)
    B(None, 0, -113, 140, 520, 19, 335, '3d4138')
    for x in range(-210, 250, 42):
        B(None, x, -103, 146, 4, 4, 331, '603823')
    seat = G(None, -12, -43, 0, .3)
    B(seat, 0, -20, 125, 116, 32, 162, t.walnut, 15)
    B(seat, 0, -6, 125, 103, 26, 149, '5f2117', 13)
    for x in (-30, 0, 30):
        for z in (116, 146, 176):
            B(seat, x, 8, z, 5, 4, 5, t.bronze, 1)
    B(None, 0, 49, 61, 368, 118, 36, t.walnut, 3)
    writing(G(None, z=79), -129, 26, -.17)
    B(None, 9, 78, 97, 114, 19, 35, '4a2115', 3)
    B(None, 9, 88, 97, 103, 2, 26, t.gold, .7)
    q = G(None, 9, 90, 97)
    q.rotation_euler.x = pi/2
    t.T(q, 0, 0, 0, 'VACANT', 21, t.black)
    area((1.56, -.67, 2.7), (0, .1, 1), 162, (1, .74, .41), .9)
    area((-1.6, -.4, 2), (0, .4, 1.2), 90, (.51, .7, 1), 1.4)
    return 320, 320


def deck():
    kit.camera((0, 0, 6), (0, 0, 0), 55)
    cam = bpy.context.scene.camera.data
    cam.type, cam.ortho_scale = 'ORTHO', 2.93
    bpy.context.scene.render.film_transparent = True
    for j in range(5):
        B(None, -5, 6-j*3, 1+j*1.6, 270, 192, 1.5, ('846a46', 'ccad75')[j%2], .5)
    B(None, -5, 0, 10, 272, 172, 3, 'b78d56', 1)
    B(None, -5, 21, 13, 255, 117, 2, 'e8d8b3', 1)
    for j in range(5):
        B(None, -12, 24+10*j, 14, 194-17*(j%2), .72, .3, 'ac946d')
    B(None, 0, -62, 16, 291, 124, 3, 'fff1d5', 1)
    for j in range(5):
        B(None, 0, -95+17.5*j, 18, 258, .56, .25, 'b3a188')
    for x in (-89, 89):
        P(None, [(x, -10, 17), (x, -9, 26), (x, 9, 26), (x, 11, 12)], 3.6, t.bronze)
        P(None, [(x, -9, 29), (x, 8, 29)], 1, t.gold)
    area((-1.2, 1.1, 3), (0, 0, 0), 171, (1, .91, .82), 1.4)
    area((1.1, -.9, 2), (0, 0, 0), 76, (.73, .87, 1), 1.4)
    return 586, 502


def relief(outline, paint='db2018'):
    """A single enamel casting on a dark undercut, centred in a 40-unit jig."""
    kit.camera((0, 0, 2), (0, 0, 0), 55)
    scene = bpy.context.scene
    scene.camera.data.type, scene.camera.data.ortho_scale = 'ORTHO', .40
    scene.render.film_transparent = True
    n = len(outline)
    for z, scale, colour in ((0, 1.10, '4c271a'), (3, 1, paint)):
        vertices = [(x*scale, y*scale, z+h) for h in (0, 3) for x, y in outline]
        faces = [list(range(n)), list(reversed(range(n, 2*n)))]
        for i in range(n):
            j = (i+1) % n
            faces.append((i, i+n, j+n, j))
        ob = t.mesh(None, vertices, faces, M(colour, .34, .13))
        bevel = ob.modifiers.new('Rolled lip', 'BEVEL')
        bevel.width, bevel.segments = .011, 4
        bevel.harden_normals = True
    area((-.6, .8, 1), (0, 0, 0), 28, (1, .92, .78), .65)
    area((.7, -.6, 1), (0, 0, 0), 10, (.78, .86, 1), .8)
    return 320, 320


def turn():
    return relief([(-8, -17), (8, -17), (8, 1), (17, 1), (0, 17), (-17, 1), (-8, 1)])


def close():
    # One casting, not two sticks with a raised seam at the intersection.
    return relief([(-17, -11), (-11, -17), (0, -6), (11, -17), (17, -11), (6, 0),
                   (17, 11), (11, 17), (0, 6), (-11, 17), (-17, 11), (-6, 0)])


def tick():
    return relief([(-17, 1), (-11, -5), (-4, 2), (11, -16), (17, -11),
                   (-3, 16)], '197844')


def corner_office(lit=False):
    """A terracotta corner bank with a limestone parapet and glazed shop doors."""
    kit.camera((3.6, -4.4, 3.4), (0, 0, .65), 50)
    scene = bpy.context.scene
    scene.camera.data.type, scene.camera.data.ortho_scale = 'ORTHO', 2.46
    scene.render.film_transparent = True
    scene.render.image_settings.color_mode = 'RGBA'
    brick, stone, lintel = 'a25235', 'f6d39a', 'd48c52'
    pane = M('ffc258', light=2.2) if lit else M('233449', .24, .25)
    lobby = M('ffbf52', light=3 if lit else .75)
    B(None, 0, 0, 64, 94, 86, 123, brick, 1)
    for z, w, height, paint in ((3, 110, 6, '59443b'), (8, 101, 5, stone),
                                (47, 102, 5, stone), (120, 100, 5, lintel),
                                (126, 106, 7, stone), (130, 96, 2, '6b4a34')):
        B(None, 0, 0, z, w, w-8, height, paint, 1)
    for angle, span in ((0, 94), (-pi/2, 86)):
        wall = G(None, a=angle)
        edge = (180-span)/2
        for x in (-span/2+4, span/2-4):
            B(wall, x, edge, 64, 7, 6, 112, lintel, .8)
        for x in (-24, 0, 24):
            door = not angle and x == 0
            for z in (28, 67, 101):
                B(wall, x, edge, z, 18, 3, 29, '44281e', .6)
                B(wall, x, edge+2, z, 12, 2, 24, lobby if z == 28 else pane)
                B(wall, x, edge+3, z+5, 13, 1, 2, '6d4027')
                B(wall, x, edge+2, z+14, 19, 5, 3, stone, .5)
                if z > 28:
                    B(wall, x, edge+2, z-13, 18, 6, 3, stone, .5)
                elif door:
                    B(wall, x, edge+5, 22, 18, 5, 27, '211f26')
                    B(wall, x, edge+5, 38, 28, 17, 5, '70231c', 1)
                    B(wall, x, edge+9, 10, 22, 13, 4, stone, 1)
        B(wall, 0, edge+1, 135, span+5, 6, 9, stone, 1)
        B(wall, 0, -edge-1, 135, span+5, 6, 9, stone, 1)
    B(None, -26, -19, 141, 17, 19, 25, brick, 1)
    B(None, -26, -19, 154, 21, 23, 5, stone, 1)
    area((-.7, -3, 3.6), (0, 0, .6), 235, (1, .87, .68), 2)
    area((3, .7, 2), (0, 0, .6), 96, (.68, .8, 1), 1.8)
    return 384, 432


def corner_lit():
    return corner_office(lit=True)


if __name__ == '__main__':
    folder, *names = sys.argv[sys.argv.index('--')+1:]
    folder = Path(folder).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    for draw in (informant, deck, frontage, vacant, turn, close, tick, corner_office, corner_lit):
        if names and draw.__name__ not in names:
            continue
        scene = kit.rig()
        t.prepare()
        scene.render.resolution_x, scene.render.resolution_y = draw()
        path = folder / ('insert-' + draw.__name__ + '.png')
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        kit.motor.remove_stamps(path)
