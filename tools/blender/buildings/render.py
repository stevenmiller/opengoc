# SPDX-License-Identifier: GPL-3.0-or-later
"""Build stacked street models and paving in Blender. Only modules feed the pack."""
import argparse
from math import cos, sin
from pathlib import Path
from random import Random
import sys

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from buildings import layout, roofs, surfaces, weather
from vehicles import render as studio

# Model in projected pixels along the two walls and in vertical screen pixels.
# The camera looks along +Y: moving 1 along either wall moves 1 across and
# half a pixel down/up. Keep the front corner at (96, 128) in every module.
SCALE = 38
RISE = SCALE * cos(studio.layout.PITCH)
SIDE = layout.WIDTH // 2


class Module:
    """Batch the masonry and fittings into one mesh per floor."""
    def __init__(self):
        self.vertices, self.faces, self.inks = [], [], []
        self.lift = 0
        # Street pieces (id, x, y) this module supplies; ground wear is decided per piece.
        self.cells = ()

    def floor(self, build, rows):
        self.lift += rows*32
        build(self)
        self.lift -= rows*32

    def box(self, ink, u, v, z, w, d, h, slope=0):
        # slope is the height difference across the depth (awnings and glazing).
        self.prism(ink, ((u, v), (u+w, v), (u+w, v+d), (u, v+d)), z, h, slope)

    def prism(self, ink, footprint, z, h, slope=0):
        # A four-sided footprint also allows a chamfered quay.
        i = len(self.vertices)
        for top in (0, h):
            for j, (x, y) in enumerate(footprint):
                rise = self.lift + z + top + (slope if j >= 2 else 0)
                self.vertices.append(((x+y-SIDE)/SCALE, (y-x)/SCALE, rise/RISE))
        for quad in ((3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4),
                     (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)):
            self.faces.append(tuple(i+j for j in quad))
            self.inks.append(ink)

    def front(self, ink, x, z, w, h, depth):
        self.box(ink, x, -depth, z, w, depth, h)

    def side(self, ink, x, z, w, h, depth):
        self.box(ink, SIDE, x, z, depth, w, h)

    def finish(self, name, paints):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.vertices, [], self.faces)
        slots = {ink: i for i, ink in enumerate(sorted(set(self.inks)))}
        for ink in slots:
            mesh.materials.append(paints[ink])
        for polygon, ink in zip(mesh.polygons, self.inks):
            polygon.material_index = slots[ink]
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj


def masonry(m, height, bricks=('clay', 'rust', 'buff')):
    rng = Random(51)
    m.box('mortar', 0, 0, 0, SIDE, SIDE, height)
    for face in (m.front, m.side):
        for row in range(height // 2):
            for x in range(-3*(row % 2), SIDE, 6):
                brick = rng.choice((*bricks, bricks[0], bricks[0]))
                face(brick, max(x, 0), 2*row, min(x+6, SIDE)-max(x, 0)-0.32, 1.68, 0.23)
        for z, h, depth, ink in ((0, 2, 1, 'sand'), (height-5, 2, 1, 'iron'),
                                 (height-3, 2, 1.8, 'sand'), (height-1, 1, 2.2, 'cream')):
            face(ink, 0, z, SIDE, h, depth)
    drain_bay(m, 0, height, bricks)


def drain_bay(m, bottom, height, bricks=('clay', 'rust', 'buff')):
    # Keep this bay clear of windows and identical on both full-height floors.
    m.side('mortar', 64, bottom, 16, height, 0.5)
    for z in range(bottom, bottom+height, 2):
        for x in (64, 72):
            m.side(bricks[int(z % 6 == 0)], x, z, 7.8, 1.8, 0.7)
    m.side('iron', 72, bottom, 2.7, height, 2.8)
    for z in range(bottom+4, bottom+height, 16):
        m.side('zinc', 71.6, z, 3.5, 1.2, 3.2)


def sash(face, x, z, w, h, shade):
    face('iron', x-1, z-1, w+2, h+2, 0.8)
    face('glass', x, z, w, h, 1)
    face('sky', x+1, z+h/2, w-2, h/2-1, 1.1)
    face('linen', x+1, z+h-shade, w-2, shade, 1.2)
    for dx in (0, w/2-0.45, w-1):
        face('cream', x+dx, z, 0.95, h, 1.45)
    for dy in (0, h/2, h-1):
        face('sand', x, z+dy, w, 1.3, 1.65)
    face('sand', x-2, z+h+1, w+4, 3, 1.7)
    face('cream', x-2, z-3, w+4, 2.5, 2.6)


def shop(m):
    masonry(m, layout.FLOOR)
    f = m.front
    # The shop reaches half a grid row lower than a repeatable floor.
    m.box('slate', 0, 0, -16, SIDE, SIDE, 16)
    for face in (f, m.side):
        face('slate', 0, -16, SIDE, 22, 1.1)
        for x in range(0, SIDE, 12):
            face('sand', x, -13, 11.5, 9, 1.4)
        face('sand', 0, -2, SIDE, 2, 1.6)
    for x in (14, 42):
        m.side('iron', x, -10, 14, 5, 1.7)
        for i in range(4):
            m.side('zinc', x+2+i*3, -10, 0.7, 5, 2)
    # A deep green timber shopfront with a glazed door and brass kick plate.
    f('enamel', 4, -12, 87, 68, 1.8)
    f('glass', 9, 4, 46, 41, 2)
    for x in (10, 25, 40):
        f('sky', x, 27, 13, 15, 2.1)
        f('brass', x, 4, 1, 39, 2.3)
        f('oak', x, -9, 13, 9, 2.1)
        for i in range(3):
            f(('buff', 'linen', 'brass')[i], x+2+i*3.5, 6, 3, 8+(i+x)%6, 2.4)
    for z in (4, 25, 44):
        f('oak', 8, z, 48, 1.8, 2.8)
    f('iron', 62, -11, 23, 58, 2)
    f('oak', 64, -10, 19, 54, 2.2)
    f('glass', 66, 7, 15, 34, 2.4)
    f('brass', 66, -8, 15, 3, 2.5)
    f('brass', 80, 9, 1.5, 6, 3.2)
    for z in (7, 33, 40):
        f('brass', 66, z, 15, 1, 2.6)
    for x in (5, 57, 86):
        f('enamel', x, -12, 3, 60, 3)
        f('brass', x, 44, 3, 3, 3.2)
    for z in (48, 54):
        f('brass', 5, z, 85, 1.2, 2.3)
    for step in range(3):
        f('sand', 61, step*2-16, 25, 2, 8-2*step)
    for i in range(10):
        ink = 'wine' if i % 2 else 'linen'
        m.box(ink, 10+i*5, -9, 40, 5, 8, 1.3, 6)
        m.box(ink, 10+i*5, -9, 36, 5, 0.8, 4)
    for x in (14, 42):
        sash(m.side, x, 10, 17, 36, 8)


def storey(m):
    masonry(m, layout.FLOOR)
    for x, shade in ((9, 5), (39, 13), (69, 8)):
        sash(m.front, x, 12, 18, 39, shade)
    for x in (10, 41):
        sash(m.side, x, 13, 17, 37, 6)
    # Projecting iron landing, ladder and railing. Repeating the module
    # continues the ladder, with no neighbouring floor baked into this one.
    m.box('iron', 96, 5, 8, 9, 49, 2)
    for z in (10, 18, 24):
        m.box('zinc', 104, 5, z, 1, 49, 1)
    for v in range(5, 55, 4):
        m.box('iron', 104, v, 10, 0.9, 0.9, 15)
    for v in (27, 36):
        m.box('iron', 105, v, 0, 1.5, 1.5, layout.FLOOR)
    for z in range(0, layout.FLOOR, 4):
        m.box('zinc', 105, 27, z, 1.1, 10, 1)


def attic(m):
    masonry(m, layout.FLOOR // 2)
    for face in (m.front, m.side):
        for x in (8, 29, 50, 81):
            sash(face, x, 7, 10, 14, 3)


def roof(m):
    b = m.box
    b('slate', 0, 0, 0, SIDE, SIDE, 2)
    for i in range(1, SIDE, 8):
        b('zinc', i, 1, 2, 0.65, 94, 0.35)
    roofs.patch(m, 11, 53, 2, 14, 18)
    roofs.patch(m, 70, 57, 2, 20, 14)
    # Raised party walls at the rear, low coping on the two street faces.
    for x, y, w, d, height in ((3, 0, 93, 3, 6), (93, 3, 3, 90, 6),
                               (0, 0, 3, 93, 18), (0, 93, 96, 3, 34)):
        b('rust', x, y, 2, w, d, height)
        b('sand', x, y, height+2, w, d, 2)
    # Step the stack onto the deck so its cap clears even the clipped rear edge.
    b('clay', 35, 70, 2, 14, 7, 36)
    b('sand', 34, 69, 38, 16, 9, 2)
    for x in (37, 44):
        b('iron', x, 71, 40, 4, 4, 0.4)
    for x in range(8, 96, 16):
        b('clay', x, 91, 2, 4, 2, 28)
    for z in (10, 21, 30):
        b('sand', 0, 90, z, 96, 3, 1.2)
    # A sawtooth lantern with raised copper mullions and a capped twin flue.
    b('iron', 23, 16, 2, 57, 36, 4)
    for y in (16, 34):
        b('enamel', 23, y+16, 6, 57, 2, 10)
        b('sky', 23, y, 6, 57, 18, 1, 9)
        for x in range(23, 81, 8):
            b('brass', x, y, 7, 1, 18, 0.9, 9)
        b('zinc', 23, y+17, 16, 57, 1, 1)
    b('clay', 43, 60, 2, 21, 12, 23)
    b('sand', 42, 59, 25, 23, 14, 3)
    for x in (45, 56):
        b('rust', x, 62, 28, 6, 6, 5)
        b('iron', x+1, 63, 33, 4, 4, 0.3)


GOLD = ('wheat', 'ochre', 'sand')


def foundation(m):
    m.box('slate', 0, 0, -16, 96, 96, 16)
    for face in (m.front, m.side):
        for x in range(0, 96, 12):
            face('sand', x, -14, 11.5, 12, 1.4)
        face('cream', 0, -2, 96, 2, 2)


def entrance(m, x, ink):
    f = m.front
    f('iron', x, 0, 25, 49, 1.5)
    for dx in (1, 13):
        f(ink, x+dx, 1, 11, 46, 2)
        f('glass', x+dx+1, 14, 9, 30, 2.2)
        f('brass', x+dx+1, 2, 9, 2, 2.4)
        f('brass', x+dx+5, 14, 0.8, 30, 2.6)
    for dx in (-4, 25):
        f('sand', x+dx, 0, 4, 50, 3)
    f('cream', x-6, 49, 37, 4, 5)
    for i in range(6):
        f('sand', x-3, -16+3*i, 31, 3, 17-2*i)


def tenement_shell(m):
    masonry(m, 64, GOLD)
    foundation(m)
    for x in (10, 36):
        sash(m.side, x, 11, 17, 37, 14)


def cafe(m):
    tenement_shell(m)
    f = m.front
    f('wine', 4, -14, 88, 67, 1.6)
    for x in (7, 65):
        f('glass', x, 1, 24, 38, 2)
        for dx in (0, 11, 22):
            f('brass', x+dx, 0, 1, 38, 2.4)
        for dx in (2, 15):
            f('linen', x+dx, 5, 6, 4, 2.3)
            f('brass', x+dx+2.5, 0, 1, 5, 2.4)
        for z in (-12, 0, 27):
            f('brass', x, z, 24, 1, 2.6)
        m.box('wine', x-1, -10, 36, 26, 10, 1, 7)
        m.box('wine', x-1, -10, 31, 26, 1, 5)
        m.box('brass', x-1, -10.2, 32, 26, 1, 1)
    entrance(m, 35, 'enamel')
    for z in (46, 51):
        f('brass', 5, z, 86, 1, 2.2)


def tenement(m):
    tenement_shell(m)
    entrance(m, 10, 'oak')
    for x in (50, 69):
        sash(m.front, x, 11, 15, 37, 7)
    for x in (3, 43, 89):
        m.front('cream', x, 3, 2, 54, 1.4)


def balcony(m):
    masonry(m, 64, GOLD)
    for face in (m.side, m.front):
        for x in (9, 34):
            sash(face, x, 10, 19, 39, 5+x%7)
    sash(m.front, 65, 10, 19, 39, 16)
    m.front('sand', 5, 5, 53, 3, 9)
    for z in (9, 21):
        m.box('iron', 5, -9, z, 53, 1, 1.6)
    for x in range(5, 59, 3):
        m.box('iron', x, -9, 8, 1, 1, 14)
    for x in (5, 31, 57):
        m.box('brass', x, -9, 21, 1.7, 1.7, 2)


def loft(m):
    masonry(m, 32, GOLD)
    for face in (m.front, m.side):
        for x in (9, 34, 67):
            sash(face, x, 7, 17, 15, 4)


def casement(face, x, z, w, h):
    face('iron', x-1, z-1, w+2, h+2, 1.1)
    for i in range(4):
        for j in range(4):
            pane = 'sky' if (i+j*2+x) % 7 == 2 else 'glass' if j < 2 else 'smoke'
            face(pane, x+i*w/4, z+j*h/4, w/4-1, h/4-1, 1.3)
    face('zinc', x-2, z-3, w+4, 2, 2)
    face('sand', x-2, z+h+1, w+4, 2, 1.6)


def warehouse(m):
    masonry(m, 64, ('tile', 'rust', 'clay'))
    foundation(m)
    f = m.front
    f('iron', 8, -15, 57, 65, 1.8)
    for i in range(10):
        x = 10+i*5.4
        f('oak' if i % 3 else 'rust', x, -13, 5, 59, 2)
        f('smoke', x+0.3, 28, 4.3, 13, 2.2)
    for x in (10, 35, 38, 62):
        f('iron', x, -12, 1.2, 60, 2.4)
    for z in (-12, 25, 43):
        f('iron', 10, z, 54, 2, 2.5)
    for x in (31, 41):
        f('brass', x, 8, 1.3, 6, 2.6)
    m.box('iron', 5, -12, 47, 63, 12, 2, 4)
    for x in range(6, 68, 4):
        m.box('zinc', x, -12, 49, 0.8, 12, 0.6, 4)
    casement(f, 72, 12, 16, 29)
    casement(m.side, 9, 12, 46, 30)


def mill(m):
    masonry(m, 64, ('tile', 'rust', 'clay'))
    for face in (m.front, m.side):
        for x in (3, 57, 89):
            face('rust', x, 2, 4, 55, 1.3)
        casement(face, 12, 12, 40, 34)
    casement(m.front, 64, 12, 20, 34)
    for x in (17, 47, 76):
        m.front('iron', x, 52, 3, 3, 2)
        m.front('zinc', x+1, 53, 1, 1, 2.4)


def limestone(m):
    m.box('mortar', 0, 0, 0, 96, 96, 64)
    for face in (m.front, m.side):
        for i in range(8):
            for x in range(-8*(i % 2), 96, 16):
                face('stone', max(0, x), i*8, min(x+16, 96)-max(0, x)-0.45, 7.55, 0.6)
        for z, h, ink, depth in ((0, 4, 'sand', 2), (54, 3, 'lead', 1.6),
                                 (57, 4, 'stone', 2.4), (61, 3, 'cream', 3)):
            face(ink, 0, z, 96, h, depth)
        for x in (1, 30, 60, 89):
            face('stone', x, 4, 6, 50, 2.5)
            face('cream', x+1, 6, 1, 46, 3)
            for z in (4, 50):
                face('cream', x-1, z, 8, 4, 3.2)


def bank(m):
    foundation(m)
    limestone(m)
    entrance(m, 36, 'enamel')
    for face, bays in ((m.front, (10, 68)), (m.side, (10, 39, 68))):
        for x in bays:
            face('iron', x, 6, 17, 39, 1.4)
            for i in range(3):
                face('smoke', x+1+i*5, 8, 4.5, 34, 1.6)
            for z in (15, 32, 39):
                face('brass', x, z, 17, 1, 2)
            face('cream', x-1, 45, 19, 3, 2)
            face('sand', x+6, 43, 5, 7, 3)


def office(m):
    limestone(m)
    for face in (m.front, m.side):
        for x in (10, 39, 68):
            sash(face, x, 14, 17, 32, 4+x%11)
            face('enamel', x, 5, 17, 5, 1.8)
            for dx in (3, 8, 13):
                face('brass', x+dx, 6, 1, 3, 2)


def penthouse(m):
    roofs.tar(m)
    for i in range(4):
        m.box('stone', 2+i*3, 60+i*3, 3+i*6, 38-i*6, 34-i*6, 6)
        m.box('cream', 1+i*3, 59+i*3, 8+i*6, 40-i*6, 36-i*6, 1)
    for x in range(5, 34, 5):
        m.box('lead', x, 59, 4, 3, 1, 4)


def tower(m, west=False):
    penthouse(m)
    x, y = (2, 15) if west else (38, 47)
    m.box('stone', x, y, 6, 43, 43, 76)
    for dx in range(4, 42, 9):
        for z in (28, 55):
            m.box('enamel', x+dx, y-1, z, 6, 1, 22)
            m.box('enamel', x+43, y+dx, z, 1, 6, 22)
            for h in (4, 14):
                m.box('brass', x+dx, y-2, z+h, 6, 1, 1)
                m.box('brass', x+44, y+dx, z+h, 1, 6, 1)
    for i in range(4):
        m.box('enamel', x+4*i, y+4*i, 82+4*i, 43-8*i, 43-8*i, 4)
        m.box('brass', x+4*i, y+4*i, 85+4*i, 43-8*i, 43-8*i, 1)


def rowhouse(m, base=tenement, upper=balcony):
    # The entire terrace is one grid, including three reused second-floor
    # cells. Render those courses in place so the adjoining bricks line up.
    base(m)
    m.floor(upper, 2)
    m.floor(roofs.mansard, 4)
    m.box('rust', 2, 33, 131, 22, 23, 49)
    for z in (157, 172, 179):
        m.box('sand', 1, 32, z, 24, 25, 2)
    for x in (5, 15):
        m.box('clay', x, 39, 181, 6, 6, 6)
        m.box('iron', x+1, 40, 187, 4, 4, 0.4)


def hall(m):
    foundation(m)
    masonry(m, 96, ('rust', 'tile', 'clay'))
    entrance(m, 36, 'oak')
    for face, bays in ((m.front, (9, 71)), (m.side, (8, 31, 54, 77))):
        for x in bays:
            face('sand', x-2, 8, 17, 63, 1.6)
            face('iron', x, 10, 13, 60, 2)
            for i in range(6):
                face('sand', x+i, 71+i*1.4, 13-2*i, 1.6, 1.6)
            for dx in (1, 5, 9):
                face('sky' if dx == 5 else 'smoke', x+dx, 12, 3, 54, 2.3)
            for z in range(20, 67, 9):
                face('brass', x, z, 13, 0.9, 2.5)
            face('cream', x-3, 7, 19, 2, 3)
    for i in range(4):
        m.front('sand', 32+i*4, 59+i*4, 32-i*8, 3, 2)
    m.floor(roofs.pitched, 3)
    for i in range(4):
        m.box('sand', 52+i*2, 74+i*2, 96+i*8, 24-i*4, 21-i*4, 8)
    m.box('enamel', 60, 82, 128, 7, 7, 6)


def lantern(m):
    # A centre lot with only its high roof exposed between other buildings.
    warehouse(m)
    m.floor(roofs.tar, 2)
    for x in (12, 78):
        m.box('zinc', x, 69, 67, 5, 5, 8)
        m.box('lead', x-1, 68, 75, 7, 7, 1)


def annex(m, extra=0):
    bank(m)
    m.floor(office, 2)
    m.floor(loft, 4)
    if extra:
        m.floor(loft, 5)
    m.floor(roofs.tar, 5+extra)


def spire(m):
    # The tower sits on a stepped plinth instead of the two skylights.
    roofs.tar(m, glazed=False)
    for i in range(3):
        m.box('stone', 19+3*i, 19+3*i, 3+4*i, 58-6*i, 58-6*i, 3)
        m.box('lead', 19+3*i, 19+3*i, 6+4*i, 58-6*i, 58-6*i, 1)
    m.box('stone', 28, 28, 15, 40, 40, 31)
    for x in range(32, 66, 7):
        m.box('lead', x, 27, 20, 4, 1, 19)
        m.box('lead', 68, x, 20, 1, 4, 19)
    for z, inset in ((46, 31), (80, 36), (114, 39)):
        w = 96-2*inset
        m.box('stone', inset, inset, z, w, w, 34)
        m.box('cream', inset-1, inset-1, z, w+2, w+2, 3)
        for x in range(inset+3, inset+w-2, 5):
            m.box('enamel', x, inset-1, z+5, 3, 1, 26)
            m.box('enamel', inset+w, x, z+5, 1, 3, 26)
    for i in range(8):
        m.box('enamel', 39+i, 39+i, 148+7*i, 18-2*i, 18-2*i, 7)
    m.box('brass', 47, 47, 204, 2, 2, 14)


def gate(m):
    surfaces.paving(m)
    for face in (m.front, m.side):
        for x in (0, 42, 84):
            face('rust', x, -16, 12, 69, 4)
            face('sand', x-1, 53, 14, 4, 6)
            face('sand', x, -16, 12, 9, 5)
        for x in (12, 54):
            for i in range(10):
                h = 47-abs(i-4.5)*2
                face('iron', x+i*3, -14, 1, h, 1)
                face('brass', x+i*3, h-14, 1.3, 2, 1.4)
            for z in (-9, 9, 20):
                face('iron', x, z, 30, 2, 2)
    for x, y, w, d in ((0, 0, 5, 96), (5, 91, 91, 5)):
        m.box('tile', x, y, -16, w, d, 33)
        m.box('sand', x, y, 17, w, d, 2)


def cutbase(m):
    foundation(m)
    roofs.cutaway(m)


def allowance(m, name):
    if name == 'gate':
        m.box('rust', -2, 0, -16, 2, 96, 82)
        m.box('rust', 0, 96, -16, 96, 2, 82)
        return
    if surfaces.is_ground(name):
        return
    # Overscan is local to a module, never a crop through the next floor.
    # Give the shop a pavement; other modules have a four-pixel sill return.
    if name in ('shop', 'flats', 'depot', 'cafe', 'bank', 'cutbase', 'rowhouse', 'terrace', 'hall', 'works',
                'lantern', 'annex', 'mezzanine'):
        m.box('sand', -32, -32, -19, 160, 160, 3)
    else:
        m.box('slate', 0, 0, -4, 96, 96, 4)
        m.front('sand', 0, -3, 96, 2, 1.6)
    if name in ('annex', 'mezzanine'):
        z = 32*layout.EXTRA_ROWS[name]
        m.box('lead', -2, 0, z, 2, 96, 24)
        m.box('lead', 0, 96, z, 96, 2, 24)
    if name == 'lantern':
        m.box('lead', 0, 96, 64, 96, 2, 8)
    if name == 'hall':
        m.box('tile', -2, 0, 96, 2, 96, 22)
        m.box('rust', 0, 96, 96, 96, 2, 46)
    if name in ('rowhouse', 'works'):
        m.box('rust', -2, 0, 128, 2, 64, 70)
        m.box('lead', -2, 64, 128, 2, 32, 54)
        m.box('lead', 0, 96, 128, 96, 2, 22)
    if name in ('tower', 'west'):
        # The two views have different stepped returns at the roofline.
        if name == 'west':
            m.box('stone', -2, 14, 0, 2, 82, 100)
            m.box('stone', 0, 98, 0, 16, 2, 48)
        else:
            m.box('stone', -22, 98, -8, 110, 2, 113)
    if name in ('penthouse', 'tower', 'west'):
        m.box('stone', -2, 0, 0, 2, 96, 24)
        m.box('stone', 0, 96, 0, 96, 2, 30)
    if name == 'spire':
        m.box('stone', 0, 56, 0, 40, 2, 56)
        m.box('stone', 0, 96, 0, 32, 2, 56)
        m.box('enamel', -16, 80, 0, 64, 1, 224)
    if name == 'roof':
        m.box('rust', 0, 96, 0, 40, 2, 52)
    if name in ('mansard', 'pitched', 'tar', 'cutaway', 'cutbase', 'spire'):
        # Shallow party wall on the two hidden sides of the roof.
        m.box('lead', -2, 0, 0, 2, 96, 26)
        m.box('lead', 0, 96, 0, 96, 2, 26)
    if name in ('balcony', 'tar'):
        m.box('wheat' if name == 'balcony' else 'slate', 94, 0, -18, 2, 96, 14)
    if name in ('storey', 'balcony'):
        # The last column includes a projecting drain bay. Its backplate
        # overlaps either another storey or the shop, never a window.
        bricks = GOLD if name == 'balcony' else ('clay', 'rust', 'buff')
        m.box(bricks[0], 94, 60, -48, 2, 36, 48)
        drain_bay(m, -48, 48, bricks)


# Shared with the overhead views (overhead.py): one set of paints for every picture.
COLOURS = {
    'clay': (0.38, 0.116, 0.062), 'rust': (0.23, 0.065, 0.036), 'buff': (0.53, 0.22, 0.114),
    'mortar': (0.064, 0.05, 0.039), 'sand': (0.62, 0.46, 0.31), 'cream': (0.95, 0.81, 0.57),
    'iron': (0.013, 0.016, 0.023), 'slate': (0.13, 0.15, 0.16), 'zinc': (0.29, 0.33, 0.36),
    'glass': (0.009, 0.023, 0.037), 'sky': (0.07, 0.23, 0.35), 'linen': (0.88, 0.69, 0.46),
    'oak': (0.27, 0.09, 0.032), 'brass': (0.83, 0.43, 0.082), 'wine': (0.53, 0.018, 0.024),
    'enamel': (0.013, 0.105, 0.092), 'wheat': (0.56, 0.32, 0.125),
    'asphalt': (0.065, 0.063, 0.060), 'tar': (0.025, 0.023, 0.023), 'grit': (0.125, 0.115, 0.105),
    'repair': (0.043, 0.042, 0.041),
    'joint': (0.17, 0.15, 0.126), 'paver': (0.375, 0.34, 0.288), 'chalk': (0.45, 0.415, 0.355),
    'granite': (0.245, 0.22, 0.193), 'grass': (0.11, 0.16, 0.045),
    'moss': (0.045, 0.085, 0.02), 'leaf': (0.28, 0.31, 0.08),
    'river': (0.019, 0.054, 0.093), 'wash': (0.085, 0.15, 0.22), 'foam': (0.16, 0.24, 0.28),
    'quay_stone': (0.42, 0.39, 0.34),
    'wet_stone': (0.078, 0.084, 0.078), 'coping': (0.78, 0.69, 0.53),
    'smoke': (0.047, 0.106, 0.145), 'stone': (0.51, 0.465, 0.37),
    'ochre': (0.39, 0.19, 0.065), 'tile': (0.37, 0.068, 0.032), 'lead': (0.078, 0.10, 0.125),
}


def remove_stamps(path):
    # Blender writes the date, render time and source filename even with no
    # visible stamp. Drop those ancillary chunks, retaining colour management,
    # compressed pixels and CRCs verbatim. Blender's Python needs no Pillow.
    data = path.read_bytes()
    clean = bytearray(data[:8])
    pos = 8
    while pos < len(data):
        end = pos + 12 + int.from_bytes(data[pos:pos+4], 'big')
        if data[pos+4:pos+8] not in (b'tEXt', b'tIME', b'eXIf'):
            clean.extend(data[pos:end])
        pos = end
    path.write_bytes(clean)


def main(output, selected, blends=None):
    if blends is not None:
        if blends.is_relative_to(Path(__file__).resolve().parents[3]):
            raise ValueError('save experimental scenes outside the repository')
        blends.mkdir(parents=True, exist_ok=True)
    output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Sky')
    studio.rig(scene)
    scene.camera.location.z = 12 * sin(studio.layout.PITCH)
    scene.view_settings.exposure -= 0.35
    scene.cycles.samples = 4
    paints = {name: studio.paint(name, color, roughness=0.65) for name, color in COLOURS.items()}
    for paint in paints.values():
        weather.weather(paint)

    def render(name, width, height):
        scene.camera.data.ortho_scale = max(width, height)/SCALE
        scene.render.resolution_x = width * layout.SAMPLES
        scene.render.resolution_y = height * layout.SAMPLES
        path = output / f'{name}.png'
        if blends is not None:
            # Save a self-contained copy, not a growing collection of hidden
            # meshes. F12 in a reopened copy must not overwrite the pack input.
            scene.render.filepath = f'//{name}-experiment.png'
            target = blends / f'{name}.blend'
            bpy.ops.wm.save_as_mainfile(filepath=str(target), copy=True, compress=True, relative_remap=False)
            if not target.is_file():
                raise RuntimeError(f'could not save {name}')
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        remove_stamps(path)

    builders = dict(shop=shop, storey=storey, attic=attic, roof=roof,
                    depot=warehouse, mill=mill, cafe=cafe,
                    bank=bank, office=office, penthouse=penthouse, rowhouse=rowhouse,
                    tower=tower, spire=spire, west=lambda m: tower(m, True), terrace=lambda m: rowhouse(m, cafe),
                    hall=hall, lantern=lantern, gate=gate, annex=annex,
                    mezzanine=lambda m: annex(m, 1), works=lambda m: rowhouse(m, warehouse, mill),
                    flats=tenement, balcony=balcony, loft=loft, mansard=roofs.mansard,
                    tar=roofs.tar, pitched=roofs.pitched, cutaway=roofs.cutaway, cutbase=cutbase)
    builders.update(surfaces.BUILDERS)
    builders.update({name: surfaces.BUILDERS[surfaces.base(name)] for name in layout.MODULES
                     if name not in builders and surfaces.is_ground(name)})
    previews = {
        'model': [('shop', 0), ('storey', 2), ('storey', 4), ('attic', 6), ('roof', 7)],
        'model-292': [('bank', 0), ('office', 2), ('office', 4), ('office', 6), ('spire', 8)],
        'model-273': [('mezzanine', 0)],
        'model-253': [('annex', 0)],
        'model-294': [('gate', 0)],
        'model-267': [('works', 0)],
        'model-307': [('lantern', 0)],
        'model-245': [('hall', 0)],
        'model-293': [('bank', 0), ('office', 2), ('office', 4), ('office', 6), ('tower', 8)],
        'model-269': [('terrace', 0)],
        'model-268': [('rowhouse', 0)],
        'model-295': [('bank', 0), ('office', 2), ('office', 4), ('office', 6), ('penthouse', 8)],
        'model-265': [('cafe', 0), ('balcony', 2), ('balcony', 4), ('tar', 6)],
        'model-263': [('depot', 0), ('mill', 2), ('mill', 4), ('pitched', 6)],
        'model-264': [('flats', 0), ('balcony', 2), ('balcony', 4), ('loft', 6), ('mansard', 7)],
    }
    assert builders.keys() == layout.MODULES.keys()
    unknown = set(selected) - builders.keys() - previews.keys()
    if unknown:
        raise ValueError(f'unknown modules: {unknown}')
    if blends is not None:
        for name in selected or (*builders, *previews):
            target = blends / f'{name}.blend'
            if target.exists():
                raise FileExistsError(f'choose a new directory to preserve edits to {target}')
    lights = [(o, o.location.copy(), o.data.energy, o.data.size)
              for o in scene.objects if o.type == 'LIGHT']

    def light_distance(factor):
        # Distant area lights keep the same incidence across adjoining ground
        # diamonds. Preserve angular size and irradiance when moving them.
        for light, position, energy, size in lights:
            light.location = position*factor
            light.data.energy = energy*factor**2
            light.data.size = size*factor

    def discard(obj):
        mesh = obj.data
        bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.meshes.remove(mesh)

    for name, build in builders.items():
        if selected and name not in selected:
            continue
        light_distance(15 if surfaces.is_ground(name) else 1)
        module = Module()
        if surfaces.is_ground(name):
            module.cells = tuple(layout.cells(name))
        build(module)
        allowance(module, name)
        obj = module.finish(name, paints)
        height = layout.height(name)
        scene.camera.location.z = 12 * sin(studio.layout.PITCH) + (height-layout.HEIGHT)/2/RISE
        render(name, layout.WIDTH, height)
        discard(obj)
    # Tall assembled previews extend above the single-floor light rig.
    # Move both lamps back so even the spire is lit from above.
    light_distance(6)
    for name, stack in previews.items():
        if selected and name not in selected:
            continue
        part, lift = stack[-1]
        extra = max(0, lift+layout.EXTRA_ROWS.get(part, 0)-7)*32
        scene.camera.location.z = 12 * sin(studio.layout.PITCH) + (122+extra/2)/RISE
        objects = []
        for part, lift in stack:
            module = Module()
            builders[part](module)
            obj = module.finish(part, paints)
            obj.location.z = lift * 32/RISE
            objects.append(obj)
        render(name, 224, 400+extra)
        for obj in objects:
            discard(obj)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='PNG output folder')
    parser.add_argument('names', nargs='*', help='optional module or preview names')
    parser.add_argument('--save-blends', type=Path, help='new folder outside the repository for editable scenes')
    args = parser.parse_intermixed_args(sys.argv[sys.argv.index('--') + 1:])
    main(args.output.resolve(), args.names, args.save_blends.resolve() if args.save_blends else None)
