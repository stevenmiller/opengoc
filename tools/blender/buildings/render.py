# SPDX-License-Identifier: GPL-3.0-or-later
"""Build stacked street models and paving in Blender. Only modules feed the pack."""
import argparse
from math import cos, sin
from pathlib import Path
from random import Random
import sys

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from buildings import cutaways, facades, layout, roofs, station, styles, surfaces, turf, weather
from vehicles import render as studio
from vehicles.render import remove_stamps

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
        self.variant = 0
        self.swatch = False
        self.facade = 0
        self.style = None
        self.trade = None
        self.lawn = None
        # Optional squeeze across the width and shift along the length, for
        # a model that must sit inside a lot smaller than its street tiles.
        self.squeeze = 0
        self.shift = 0

    def across(self, x):
        return self.squeeze + x*(SIDE - 2*self.squeeze)/SIDE

    def floor(self, build, rows):
        self.lift += rows*32
        build(self)
        self.lift -= rows*32

    def box(self, ink, u, v, z, w, d, h, slope=0):
        # slope is the height difference across the depth (awnings and glazing).
        self.prism(ink, ((u, v), (u+w, v), (u+w, v+d), (u, v+d)), z, h, slope)

    def prism(self, ink, footprint, z, h, slope=0, lean=(0, 0)):
        # A four-sided footprint also allows a chamfered quay.
        i = len(self.vertices)
        if self.squeeze or self.shift:
            footprint = [(self.across(x), y+self.shift) for x, y in footprint]
        for top in (0, h):
            for j, (x, y) in enumerate(footprint):
                if top:
                    x += lean[0]
                    y += lean[1]
                rise = self.lift + z + top + (slope if j >= 2 else 0)
                self.vertices.append(((x+y-SIDE)/SCALE, (y-x)/SCALE, rise/RISE))
        for quad in ((3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4),
                     (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)):
            self.faces.append(tuple(i+j for j in quad))
            self.inks.append(ink)

    def gable(self, ink, face, x, z, w, h, depth):
        # A triangular prism standing on a face: base w wide at height z, apex h higher, depth out from the wall.
        pts = ((x, z), (x+w, z), (x+w/2, z+h))
        i = len(self.vertices)
        for d in (0, depth):
            for a, up in pts:
                u, v = (a, -d) if face == 'front' else (SIDE+d, a)
                u, v = (self.across(u), v+self.shift) if face == 'front' else (self.across(SIDE)+d, v+self.shift)
                self.vertices.append(((u+v-SIDE)/SCALE, (v-u)/SCALE, (self.lift+up)/RISE))
        for quad in ((0, 1, 2), (3, 4, 5), (0, 1, 4, 3), (1, 2, 5, 4), (2, 0, 3, 5)):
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
        if self.lawn is not None:
            offset = (self.dx, self.dy) if hasattr(self, 'dx') else None
            paints = {**paints, 'turf': turf.paint(paints['grass'], self.lawn, SCALE, offset)}
        for ink in slots:
            mesh.materials.append(paints[ink])
        for polygon, ink in zip(mesh.polygons, self.inks):
            polygon.material_index = slots[ink]
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj


def masonry(m, height, bricks=('clay', 'rust', 'buff')):
    rng = Random(51 + 97*m.facade)
    if m.facade:
        bricks = facades.SCHEMES[m.facade].bricks
        facades.wear(m, height)
    fired = bricks[0] in facades.FIRED
    m.box('stone' if fired else 'mortar', 0, 0, 0, SIDE, SIDE, height)
    for face in (m.front, m.side):
        if fired:
            facades.brickwork(face, height, bricks, rng)
        else:
            # Dressed stone, limewashed headers or the plain running bond.
            w, h = {1: (16, 8), 5: (12, 4)}.get(m.facade, (6, 2))
            for row in range(height // h):
                for x in range(-(w//2)*(row % 2), SIDE, w):
                    brick = rng.choice((*bricks, bricks[0], bricks[0]))
                    face(brick, max(x, 0), h*row, min(x+w, SIDE)-max(x, 0)-.32, h-.32, .23)
        for z, h, depth, ink in ((0, 2, 1, 'sand'), (height-5, 2, 1, 'iron'),
                                 (height-3, 2, 1.8, 'sand'), (height-1, 1, 2.2, 'cream')):
            face(ink, 0, z, SIDE, h, depth)
        if m.facade:
            facades.cornice(face, m.facade, height)
    drain_bay(m, 0, height, bricks)


def drain_bay(m, bottom, height, bricks=('clay', 'rust', 'buff')):
    # Keep this bay clear of windows and identical on both full-height floors.
    if m.style != 'clapboard':
        m.side('mortar', 64, bottom, 16, height, 0.5)
        for z in range(bottom, bottom+height, 2):
            for x in (64, 72):
                m.side(bricks[int(z % 6 == 0)], x, z, 7.8, 1.8, 0.7)
    m.side('iron', 72, bottom, 2.7, height, 2.8)
    for z in range(bottom+4, bottom+height, 16):
        m.side('zinc', 71.6, z, 3.5, 1.2, 3.2)


def sash(face, x, z, w, h, shade, style=0):
    face('iron', x-1, z-1, w+2, h+2, 0.8)
    face('glass', x, z, w, h, 1)
    face('sky', x+1, z+h/2, w-2, h/2-1, 1.1)
    if style:
        facades.window(face, x, z, w, h, style)
    else:
        face('linen', x+1, z+h-shade, w-2, shade, 1.2)
    # Single-hung, triple lights and gridded casements.
    ink = facades.SCHEMES[style].frame if style in (1, 3, 5) else 'cream'
    panes = 1 if style in (1, 4) else 3 if style in (2, 5, 7) else 2
    # Keep the original narrow muntins on the plain and damaged kits.
    bars = [i*(w-1)/panes for i in range(panes+1)] if style else (0, w/2-.45, w-1)
    for dx in bars:
        face(ink, x+dx, z, 1 if style else .95, h, 1.45)
    rails = (0, h*.35, h*.7, h-1) if style in (2, 6) else (0, h*(.72 if style in (3, 7) else .5), h-1)
    for dy in rails:
        face(ink if style else 'sand', x, z+dy, w, 1.3, 1.65)
    if style in (1, 5, 6):
        face('coping', x+w/2-2, z+h-1, 4, 6, 2.2)
    face('sand', x-2, z+h+1, w+4, 3, 1.7)
    face('cream', x-2, z-3, w+4, 2.5, 2.6)


def shop(m):
    if m.style:
        return styled_wall(m, 'shop')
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
    if m.trade:
        from buildings import shopfronts
        for x in (14, 42):
            sash(m.side, x, 10, 17, 36, 8, m.facade)
        return shopfronts.build(m)
    # A deep green timber shopfront with a glazed door and brass kick plate.
    scheme = facades.SCHEMES[m.facade]
    frame = scheme.frame if scheme else 'enamel'
    f(frame, 4, -12, 87, 68, 1.8)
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
    f(scheme.door if scheme else 'oak', 64, -10, 19, 54, 2.2)
    f('glass', 66, 7, 15, 34, 2.4)
    f('brass', 66, -8, 15, 3, 2.5)
    f('brass', 80, 9, 1.5, 6, 3.2)
    for z in (7, 33, 40):
        f('brass', 66, z, 15, 1, 2.6)
    for x in (5, 57, 86):
        f(frame, x, -12, 3, 60, 3)
        f('brass', x, 44, 3, 3, 3.2)
    for z in (48, 54):
        f('brass', 5, z, 85, 1.2, 2.3)
    for step in range(3):
        f('sand', 61, step*2-16, 25, 2, 8-2*step)
    if scheme:
        facades.shop(m)
    else:
        for i in range(10):
            ink = 'wine' if i % 2 else 'linen'
            m.box(ink, 10+i*5, -9, 40, 5, 8, 1.3, 6)
            m.box(ink, 10+i*5, -9, 36, 5, 0.8, 4)
    for x in (14, 42):
        sash(m.side, x, 10, 17, 36, 8, m.facade)


def storey(m):
    if m.style:
        return styled_wall(m, 'upper')
    masonry(m, layout.FLOOR)
    for x, shade in ((9, 5), (39, 13), (69, 8)):
        sash(m.front, x, 12, 18, 39, shade, m.facade)
    for x in (10, 41):
        sash(m.side, x, 13, 17, 37, 6, m.facade)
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
    if m.style:
        return styled_wall(m, 'attic')
    masonry(m, layout.FLOOR // 2)
    for face in (m.front, m.side):
        for x in (8, 29, 50, 81):
            sash(face, x, 7, 10, 14, 3, m.facade)


def roof(m):
    b = m.box
    v = m.variant
    b(('slate', 'lead', 'granite', 'joint')[v % 4], 0, 0, 0, SIDE, SIDE, 2)
    for i in range(1, SIDE, 8):
        b('zinc', i, 1, 2, 0.65, 94, 0.35)
    roofs.patch(m, 11, 53, 2, 14, 18)
    roofs.patch(m, 70, 57, 2, 20, 14)
    # Raised party walls at the rear, low coping on the two street faces.
    for x, y, w, d, height in ((3, 0, 93, 3, 6), (93, 3, 3, 90, 6),
                               (0, 0, 3, 93, 18), (0, 93, 96, 3, 34)):
        b('rust', x, y, 2, w, d, height)
        b(('sand', 'zinc', 'cream', 'lead')[v % 4], x, y, height+2, w, d, 2)
    # Step the stack onto the deck so its cap clears even the clipped rear edge.
    b('clay', 35, 70, 2, 14, 7, 36)
    b('sand', 34, 69, 38, 16, 9, 2)
    for x in (37, 44):
        b('iron', x, 71, 40, 4, 4, 0.4)
    for x in range(8, 96, 16):
        b('clay', x, 91, 2, 4, 2, 28)
    for z in (10, 21, 30):
        b('sand', 0, 90, z, 96, 3, 1.2)
    if v == 1 and not m.swatch:
        roofs.bulkhead(m, 60, 22, 2)
    if v:
        roofs.factory_fittings(m)
        return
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


def entrance(m, x, ink, steps=(17, 15, 13, 11, 9, 7)):
    if m.facade:
        ink = facades.SCHEMES[m.facade].door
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
    for i, depth in enumerate(steps):
        f('sand', x-3, -16+3*i, 31, 3, depth)


def styled_wall(m, role):
    height = {'attic': 32, 'hall': 96}.get(role, 64)
    if role not in ('upper', 'attic'):
        foundation(m)
    styles.wall(m, role, height)
    drain_bay(m, 0, height, styles.paint(m).bricks)


def tenement_shell(m):
    masonry(m, 64, GOLD)
    foundation(m)
    for x in (10, 36):
        sash(m.side, x, 11, 17, 37, 14, m.facade)


def cafe(m):
    if m.style:
        return styled_wall(m, 'cafe')
    tenement_shell(m)
    f = m.front
    scheme = facades.SCHEMES[m.facade]
    f(scheme.frame if scheme else 'wine', 4, -14, 88, 67, 1.6)
    for x in (7, 65):
        f('glass', x, 1, 24, 38, 2)
        for dx in (0, 11, 22):
            f('brass', x+dx, 0, 1, 38, 2.4)
        for dx in (2, 15):
            f('linen', x+dx, 5, 6, 4, 2.3)
            f('brass', x+dx+2.5, 0, 1, 5, 2.4)
        for z in (-12, 0, 27):
            f('brass', x, z, 24, 1, 2.6)
        if scheme:
            facades.awning(m, x-1, 26, 36)
        else:
            m.box('wine', x-1, -10, 36, 26, 10, 1, 7)
            m.box('wine', x-1, -10, 31, 26, 1, 5)
            m.box('brass', x-1, -10.2, 32, 26, 1, 1)
    if scheme:
        facades.board(f, m.facade, 25, 49, 46, 10, 5.2)
    # The cafe has no extra toe cell under its first column. Keep
    # the risers against the facade, including in its burnt grid.
    entrance(m, 35, 'enamel', steps=(5.5, 5, 4.5, 4, 3.5, 3))
    for z in (46, 51):
        f('brass', 5, z, 86, 1, 2.2)


def tenement(m):
    if m.style:
        return styled_wall(m, 'home')
    tenement_shell(m)
    entrance(m, 10, 'oak')
    for x in (50, 69):
        sash(m.front, x, 11, 15, 37, 7, m.facade)
    for x in (3, 43, 89):
        m.front('cream', x, 3, 2, 54, 1.4)


def balcony(m):
    if m.style:
        return styled_wall(m, 'upper')
    masonry(m, 64, GOLD)
    for face in (m.side, m.front):
        for x in (9, 34):
            sash(face, x, 10, 19, 39, 5+x%7, m.facade)
    sash(m.front, 65, 10, 19, 39, 16, m.facade)
    m.front('sand', 5, 5, 53, 3, 9)
    for z in (9, 21):
        m.box('iron', 5, -9, z, 53, 1, 1.6)
    for x in range(5, 59, 3):
        m.box('iron', x, -9, 8, 1, 1, 14)
    for x in (5, 31, 57):
        m.box('brass', x, -9, 21, 1.7, 1.7, 2)


def loft(m):
    if m.style:
        return styled_wall(m, 'attic')
    masonry(m, 32, GOLD)
    for face in (m.front, m.side):
        for x in (9, 34, 67):
            sash(face, x, 7, 17, 15, 4, m.facade)


def casement(face, x, z, w, h, style):
    face('iron', x-1, z-1, w+2, h+2, 1.1)
    cols = 3 if style in (1, 4) else 6 if style in (2, 7) else 4
    rows = 2 if style in (3, 5) else 4
    for i in range(cols):
        for j in range(rows):
            pane = 'glass' if j < rows/2 else 'sky' if (i+j*2+x+style) % 7 == 2 else 'smoke'
            if style and (i*5+j+x+style*3) % 13 == 0:
                pane = 'sand' if style % 2 else 'zinc'
            face(pane, x+i*w/cols, z+j*h/rows, w/cols-1, h/rows-1, 1.3)
    face('zinc', x-2, z-3, w+4, 2, 2)
    face('sand', x-2, z+h+1, w+4, 2, 1.6)


def warehouse(m):
    if m.style:
        return styled_wall(m, 'depot')
    masonry(m, 64, ('tile', 'rust', 'clay'))
    foundation(m)
    f = m.front
    scheme = facades.SCHEMES[m.facade]
    f('iron', 8, -15, 57, 65, 1.8)
    for i in range(10):
        x = 10+i*5.4
        plank = (scheme.door if scheme else 'oak') if i % 3 else 'rust'
        f(plank, x, -13, 5, 59, 2)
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
    if scheme:
        facades.board(m.side, m.facade, 10, 46, 44, 11, 1.8)
        facades.board(f, m.facade, 17, 10, 38, 12, 3)
    casement(f, 72, 12, 16, 29, m.facade)
    casement(m.side, 9, 12, 46, 30, m.facade)


def mill(m):
    if m.style:
        return styled_wall(m, 'upper')
    masonry(m, 64, ('tile', 'rust', 'clay'))
    for face in (m.front, m.side):
        for x in (3, 57, 89):
            face(facades.SCHEMES[m.facade].stone if m.facade else 'rust', x, 2, 4, 55, 1.3)
        casement(face, 12, 12, 40, 34, m.facade)
    casement(m.front, 64, 12, 20, 34, m.facade)
    for x in (17, 47, 76):
        m.front('iron', x, 52, 3, 3, 2)
        m.front('zinc', x+1, 53, 1, 1, 2.4)


def limestone(m):
    m.box('mortar', 0, 0, 0, 96, 96, 64)
    stone = facades.SCHEMES[m.facade].stone if m.facade else 'stone'
    for face in (m.front, m.side):
        for i in range(8):
            for x in range(-8*(i % 2), 96, 16):
                face(stone, max(0, x), i*8, min(x+16, 96)-max(0, x)-0.45, 7.55, 0.6)
        for z, h, ink, depth in ((0, 4, 'sand', 2), (54, 3, 'lead', 1.6),
                                 (57, 4, 'stone', 2.4), (61, 3, 'cream', 3)):
            face(ink, 0, z, 96, h, depth)
        for x in (1, 30, 60, 89):
            face('stone', x, 4, 6, 50, 2.5)
            face('cream', x+1, 6, 1, 46, 3)
            for z in (4, 50):
                face('cream', x-1, z, 8, 4, 3.2)


def bank(m):
    if m.style:
        return styled_wall(m, 'bank')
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
    if m.style:
        return styled_wall(m, 'upper')
    limestone(m)
    for face in (m.front, m.side):
        for x in (10, 39, 68):
            sash(face, x, 14, 17, 32, 4+x%11, m.facade)
            face(facades.SCHEMES[m.facade].frame if m.facade else 'enamel', x, 5, 17, 5, 1.8)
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
    # The twin ventilation towers leave the shared front cells clear.
    b = m.box
    for offset in (13, 51):
        x, y = (10, offset) if west else (offset, 70)
        b('lead', x-2, y-2, 3, 21, 21, 4)
        top = 67 if west else 77
        b('rust', x, y, 7, 17, 17, top-7)
        for z in range(10, top-3, 3):
            b('clay', x+2, y-0.3, z, 13, 0.5, 2.6)
            b('clay', x+16.8, y+2, z, 0.5, 13, 2.6)
        for z in (28, top-18, top-4):
            b('sand', x-1, y-1, z, 19, 19, 2)
        b('lead', x-2, y-2, top, 21, 21, 2)
        b('stone', x-1, y-1, top+2, 19, 19, 1)
        b('iron', x+2, y+2, top+3, 13, 13, 0.5)


def rowhouse(m, base=tenement, upper=balcony):
    # The entire terrace is one grid, including three reused second-floor
    # cells. Render those courses in place so the adjoining bricks line up.
    base(m)
    m.floor(upper, 2)
    choice = styles.roof_choice(m.style or 'classic', m.facade)
    m.floor(lambda part: roofs.mansard(part, choice, m.swatch), 4)
    # The wall column already follows the building's address across every
    # cell and both cameras. Rotate the stack choices between street styles.
    style = styles.STYLES.index(m.style or 'classic')
    roofs.party_stack(m, (m.facade + 2*style) % 8)


def hall(m):
    if m.style:
        styled_wall(m, 'hall')
    else:
        hall_front(m)
    m.floor(roofs.pitched, 3)
    for i in range(4):
        m.box('sand', 52+i*2, 74+i*2, 96+i*8, 24-i*4, 21-i*4, 8)
    m.box('enamel', 60, 82, 128, 7, 7, 6)


def hall_front(m):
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
    # The tower sits on a stepped plinth.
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
    # An open courtyard: stop the flags at the lot edges. Overscan on
    # the two rear sides would hide the neighbouring bank's facade.
    m.box('joint', 0, 0, -19, SIDE, SIDE, 2.55)
    for x, y, ink in surfaces.slabs_between((0, 0), (SIDE, SIDE)):
        for paint, trim, height in (('grime', 0.3, 2.95), (ink, 0.75, 3)):
            u, w = max(0, x+trim), min(SIDE, x+surfaces.PITCH-trim)
            if w > u:
                m.box(paint, u, y+trim, -19, w-u, surfaces.PITCH-2*trim, height)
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


# Stone civic hall and gothic church. Each is a one-tile model: the hall has a parapet and the
# portico version adds the entrance porches; the church has a nave and a steeple on top of the same nave.
HALL = 176
LIGHT_ROOF = ('paver', 'granite')


def pyramid(m, z, rise, size=96, start=0, step=1, inks=LIGHT_ROOF):
    # A hip roof as thin slabs: each slab is a little smaller than the one below.
    d = start
    for i in range(int(rise // step)):
        s = size - 2*(d - start)
        m.box(inks[i % 2], d, d, z + i*step, s, s, step)
        d += size/2 * step / rise


def courses(face, height, width=96, ink='stone', alt='sand', block=16, row=8):
    for i in range(int(height // row)):
        for x in range(-block//2*(i % 2), width, block):
            tone = alt if (i*3 + x//block) % 5 == 0 else ink
            face(tone, max(0, x), i*row, min(x+block, width)-max(0, x)-0.45, row-0.45, 0.6)


def hall_shell(m, portico):
    foundation(m)
    m.box('mortar', 0, 0, 0, 96, 96, HALL)
    for face in (m.front, m.side):
        courses(face, HALL)
        for z, h, ink, depth in ((0, 6, 'sand', 1.8), (70, 3, 'cream', 1.6), (110, 2, 'cream', 1.4),
                                 (144, 2, 'cream', 1.4), (HALL-12, 4, 'sand', 2.6), (HALL-6, 6, 'cream', 3.4)):
            face(ink, 0, z, 96, h, depth)
        for x in (0, 93):
            face('sand', x, 0, 3, HALL, 2.4)
    # The upper windows repeat in both halls, so the pieces they share agree.
    for face in (m.front, m.side):
        for x in (12, 40, 68):
            for z in (116, 150):
                sash(face, x, z, 14, 20, 3+x % 5)
            if not portico:
                sash(face, x, 77, 14, 26, 4)
                sash(face, x, 28, 14, 36, 5)
                sash(face, x, 10, 14, 10, 2)


def portico(m):
    # Both entrance fronts: a pedimented porch of five columns and two arched doors.
    for face, side in ((m.front, 'front'), (m.side, 'side')):
        face('mortar', 6, 0, 84, 68, 1.2)
        for x in (22, 56):
            arch_front(face, x, 4, 18, 42, 'oak')
            face('brass', x+8.4, 6, 1.2, 42, 2.4)
        for x in (8, 30, 52, 74, 90):
            face('cream', x-3, 0, 6, 70, 18)
            face('sand', x-4, 0, 8, 4, 19)
            face('sand', x-4, 66, 8, 4, 19)
            for dx in (-2, 0, 2):
                face('stone', x+dx-.45, 6, .9, 58, 18.3)
        face('granite', 2, 70, 92, 6, 19)
        for x in range(4, 93, 5):
            face('coping', x, 71, 3, 5, 20)
        face('cream', 1, 76, 94, 3, 21)
        # Each successive triangle must project beyond the one behind.
        # Recess a bronze sunburst inside the stepped stone moulding.
        m.gable('lead', side, 2, 79, 92, 24, 18)
        m.gable('coping', side, 4, 79, 88, 21, 19)
        m.gable('granite', side, 12, 79, 72, 17, 19.5)
        m.gable('enamel', side, 18, 80, 60, 13, 20)
        for i in range(-5, 6):
            face('brass', 47+4*i, 81, 2, 10-abs(i)*1.6, 20.5)
        face('coping', 2, 79, 92, 1.4, 21.5)


def civic(m):
    hall_shell(m, True)
    portico(m)
    hall_roof(m)


def corner(m):
    hall_shell(m, False)
    hall_roof(m)


def hall_roof(m):
    # Nine wings meet directly. A light well here would repeat nine times.
    # Both modules share six return cells, so keep the same plain slate.
    z = HALL
    m.box('lead', -1, -1, z, 98, 98, 3)
    for i in range(8):
        m.box('slate', 4+i*11, 4, z+3, 10.4, 88, 1)
    for a in (0, 92):
        for x, y, w, d in ((a, 0, 4, 96), (4, a, 88, 4)):
            m.box('stone', x, y, z+3, w, d, 7)
            m.box('coping', x, y, z+10, w, d, 2)


def arch_front(face, x, z, w, h, ink, rim=None, depth=1.3):
    # A pointed opening made of narrowing steps.
    face(ink, x, z, w, h, depth)
    steps = 6
    for i in range(steps):
        face(ink, x+w*i/(2*steps)*0.8, z+h+i*1.4, w*(1-0.8*i/steps), 1.4, depth)
    if rim:
        face(rim, x-2, z, 2, h+4, 2)
        face(rim, x+w, z, 2, h+4, 2)


def nave(m):
    m.squeeze, m.shift = NAVE_SQUEEZE, -NAVE_SHIFT
    foundation(m)
    m.box('mortar', 0, 0, 0, 96, 96, 96)
    for face in (m.front, m.side):
        courses(face, 96, ink='stone', alt='buff')
        face('sand', 0, 0, 96, 6, 1.8)
        face('cream', 0, 88, 96, 3, 2.2)
        for x in (0, 93):
            face('sand', x, 0, 3, 96, 3.5)
    # Gable end on the left: pointed door, round windows and a gable of the same stone.
    f = m.front
    arch_front(f, 36, 4, 24, 44, 'oak', 'cream')
    f('brass', 47.5, 6, 1, 44, 2.2)
    for x in (12, 76):
        f('cream', x-1, 46, 10, 10, 2)
        f('ochre', x, 47, 8, 8, 2.4)
        f('iron', x+3.6, 47, 0.8, 8, 2.6)
    m.gable('stone', 'front', 0, 96, 96, 72, 1)
    m.gable('sand', 'front', 5, 98, 86, 63, 1.4)
    m.gable('stone', 'front', 9, 100, 78, 55, 1.8)
    arch_front(f, 42, 113, 12, 15, 'smoke', 'cream', depth=2.1)
    f('brass', 47, 113, 1.4, 21, 2.4)
    # Long right side: two lancet windows between buttresses.
    for v in (14, 58):
        m.side('sand', v, 22, 24, 62, 1.6)
        m.side('iron', v+4, 26, 16, 50, 2)
        for i in range(5):
            m.side('iron', v+4+i*1.6, 76+i*2, 16-i*3.2, 2, 2)
        for k in range(4):
            m.side('ochre', v+5+k*4, 27, 2.4, 48, 2.2)
        m.side('sand', v+10, 26, 3, 56, 2.5)
    # Each wall contributes the two piers at the start of its bays.
    # The next wall supplies the third, so the join gets no double cap.
    for v in (1, 49):
        for z, depth, height in ((0, 6, 34), (34, 5, 36), (70, 4, 25)):
            m.side('sand', v, z, 5, height, depth)
            m.side('cream', v-0.5, z+height-2, 6, 2, depth+0.5)
    # Two continuous planes. A 72-unit rise puts the back ridge point at
    # (144, 48), exactly on the first row of the adjoining gable cut.
    for direction in (-1, 1):
        for i in range(16):
            a = 48 + direction*3*i
            b = a + direction*3
            edge, end = (96, 0) if direction > 0 else (0, 96)
            ink = 'lead' if i % 3 else 'slate'
            m.prism(ink, ((a, edge), (a, end), (b, end), (b, edge)),
                    165-4.5*i, 3.4, slope=-4.5)
            for v in range(6*(i % 2), 96, 12):
                m.prism('iron', ((a, v), (a, v+0.55), (b, v+0.55), (b, v)),
                        168.4-4.5*i, 0.18, slope=-4.5)
    m.box('slate', 46.5, 0, 166, 3, 96, 3)
    m.box('lead', 95, 0, 94, 3, 96, 3)
    m.squeeze = m.shift = 0


def steeple(m):
    nave(m)
    m.shift = -NAVE_SHIFT
    # The square tower stands in the roof and rises behind the gable.
    x, y, w = 15, 15, 66
    c = w/2 - 9
    m.box('stone', x, y, 110, w, w, 150)
    for i in range(0, 150, 8):
        tone = 'sand' if (i//8) % 3 == 0 else 'stone'
        m.box(tone, x+w, y+2, 110+i, 1, w-4, 7.4)
        m.box(tone, x+2, y-1, 110+i, w-4, 1, 7.4)
    for z in (170, 250):
        m.box('cream', x-3, y-3, z, w+6, w+6, 4)
    # A tall lancet on the two visible faces, then the belfry with its louvres.
    m.box('iron', x+c, y-2, 190, 18, 1, 40)
    m.box('iron', x+w+1.5, y+c, 190, 1, 18, 40)
    for i in range(4):
        m.box('iron', x+c+i*2.4, y-2, 230+i*2, 18-4.8*i, 1, 2)
        m.box('iron', x+w+1.5, y+c+i*2.4, 230+i*2, 1, 18-4.8*i, 2)
    m.box('ochre', x+c+3, y-2.5, 192, 12, 1, 36)
    m.box('ochre', x+w+2, y+c+3, 192, 1, 12, 36)
    m.box('iron', x, y, 254, w, w, 32)
    for k in range(4):
        m.box('smoke', x+7+k*11, y-1, 262, 6, 1, 22)
        m.box('smoke', x+w+0.5, y+7+k*11, 262, 1, 6, 22)
    m.box('cream', x-6, y-6, 286, w+12, w+12, 5)
    pyramid(m, 291, 102, w+14, x-7, 2)
    m.box('brass', 47.4, 47.4, 393, 1.2, 1.2, 28)


NAVE_SHIFT = 4
NAVE_SQUEEZE = 4


def allowance(m, name):
    if name.startswith(('station', 'viaduct')):
        return
    if name == 'gate' or surfaces.is_ground(name):
        return
    if name == 'balcony' and m.style:
        # 2677 extends below the landing. Continue just the blank wall
        # and its cornice through that cut, not the old ochre backing.
        m.floor(lambda part: styles.shell(part, 32), -1)
        bricks = styles.paint(m).bricks
        m.box(bricks[0], 94, 60, -48, 2, 36, 16)
        if m.style == 'clapboard':
            styles.siding(m, m.side, -48, 16, start=60)
        drain_bay(m, -48, 48, bricks)
        return
    # Overscan is local to a module, never a crop through the next floor.
    # Give the shop a pavement; other modules have a four-pixel sill return.
    if name in ('shop', 'flats', 'depot', 'cafe', 'bank', 'rowhouse', 'terrace', 'hall', 'works',
                'lantern', 'annex', 'mezzanine', 'civic', 'corner', 'nave', 'steeple'):
        if name not in ('nave', 'steeple'):
            # The church has no ground of its own: the lawn and fence pieces
            # of the lot show round it, see `convert.SILHOUETTE`.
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
    if name in ('penthouse', 'tower', 'west'):
        m.box('stone', -2, 0, 0, 2, 96, 24)
        m.box('stone', 0, 96, 0, 96, 2, 30)
    if name == 'spire':
        m.box('stone', 0, 56, 0, 40, 2, 56)
        m.box('stone', 0, 96, 0, 32, 2, 56)
        m.box('enamel', -16, 80, 0, 64, 1, 224)
    if name == 'roof':
        m.box('rust', 0, 96, 0, 40, 2, 52)
    if name in ('mansard', 'tar', 'spire'):
        # No backing on the pitched or terraced roofs. Their skyline
        # against another roof is the actual ridge or chimney outline.
        m.box('lead', -2, 0, 0, 2, 96, 26)
        m.box('lead', 0, 96, 0, 96, 2, 26)
    if name in ('balcony', 'tar'):
        m.box('wheat' if name == 'balcony' else 'slate', 94, 0, -18, 2, 96, 14)
    if name in ('storey', 'balcony'):
        # The last column includes a projecting drain bay. Its backplate
        # overlaps either another storey or the shop, never a window.
        bricks = GOLD if name == 'balcony' else ('clay', 'rust', 'buff')
        if m.style:
            bricks = styles.paint(m).bricks
        elif m.facade:
            bricks = facades.SCHEMES[m.facade].bricks
        m.box(bricks[0], 94, 60, -48, 2, 36, 48)
        if m.style == 'clapboard':
            styles.siding(m, m.side, -48, 48, start=60)
        drain_bay(m, -48, 48, bricks)


# Shared with the overhead views (overhead.py): one set of paints for every picture.
# The three common bricks are a clear red with a dark and a light course, not a
# brown: they also train most of the shared street inks.
COLOURS = {
    'clay': (0.40, 0.040, 0.022), 'rust': (0.21, 0.019, 0.012), 'buff': (0.56, 0.098, 0.048),
    'mortar': (0.064, 0.05, 0.039), 'sand': (0.62, 0.46, 0.31), 'cream': (0.95, 0.81, 0.57),
    'iron': (0.013, 0.016, 0.023), 'slate': (0.13, 0.15, 0.16), 'zinc': (0.29, 0.33, 0.36),
    'glass': (0.009, 0.023, 0.037), 'sky': (0.07, 0.23, 0.35), 'linen': (0.88, 0.69, 0.46),
    'oak': (0.27, 0.09, 0.032), 'brass': (0.83, 0.43, 0.082), 'wine': (0.53, 0.018, 0.024),
    'enamel': (0.013, 0.105, 0.092), 'wheat': (0.56, 0.32, 0.125),
    'flag': (0.310, 0.328, 0.236), 'flag_worn': (0.330, 0.348, 0.262), 'grime': (0.205, 0.195, 0.145),
    'kerbstone': (0.175, 0.172, 0.140), 'kerb_lip': (0.060, 0.058, 0.048),
    'aggregate': (0.118, 0.106, 0.102),
    'asphalt': (0.086, 0.076, 0.074), 'tar': (0.025, 0.023, 0.023), 'grit': (0.125, 0.115, 0.105),
    'repair': (0.043, 0.042, 0.041),
    'joint': (0.17, 0.15, 0.126), 'paver': (0.375, 0.34, 0.288), 'chalk': (0.45, 0.415, 0.355),
    'granite': (0.245, 0.22, 0.193), 'grass': (0.11, 0.16, 0.045),
    'moss': (0.045, 0.085, 0.02), 'leaf': (0.28, 0.31, 0.08),
    'river': (0.019, 0.054, 0.093), 'wash': (0.085, 0.15, 0.22), 'foam': (0.16, 0.24, 0.28),
    'quay_stone': (0.42, 0.39, 0.34),
    'wet_stone': (0.078, 0.084, 0.078), 'coping': (0.78, 0.69, 0.53),
    'smoke': (0.047, 0.106, 0.145), 'stone': (0.51, 0.465, 0.37),
    'rubble': (0.215, 0.235, 0.285), 'bluestone': (0.105, 0.118, 0.150), 'bluestone_dark': (0.062, 0.071, 0.096),
    'timber': (0.300, 0.190, 0.052), 'timber_pale': (0.465, 0.310, 0.100), 'timber_dark': (0.120, 0.070, 0.019),
    'ochre': (0.39, 0.19, 0.065), 'tile': (0.37, 0.068, 0.032), 'lead': (0.078, 0.10, 0.125),
}


def sign_mesh(font, word):
    """Tessellate a whole inscription once; fit the ink, not the advance width."""
    curve = bpy.data.curves.new('Lettering', 'FONT')
    curve.font = font
    curve.body = word
    curve.space_character = 1.12
    curve.resolution_u = 4
    obj = bpy.data.objects.new('Lettering', curve)
    bpy.context.collection.objects.link(obj)
    bpy.context.view_layer.update()
    mesh = obj.to_mesh()
    points = [(v.co.x, v.co.y) for v in mesh.vertices]
    faces = [tuple(p.vertices) for p in mesh.polygons]
    obj.to_mesh_clear()
    bpy.data.objects.remove(obj, do_unlink=True)
    bpy.data.curves.remove(curve)
    if not faces:
        raise ValueError(f'no lettering for {word}')
    from buildings.shopfronts import lettering
    # Just proud of the paint, on the diagonal front wall.
    vertices = [((u-5.3-SIDE)/SCALE, (-5.3-u)/SCALE, z/RISE) for u, z in lettering(points)]
    return vertices, faces


def main(output, selected, blends=None, damage_only=False, shopfronts=False, shop_font=None):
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
    colours = COLOURS | styles.STREET | styles.PAINTS | facades.FIRED
    if shopfronts:
        # Keep the painted signs independent of the glazing and joinery.
        from buildings.shopfronts import BOARDS
        for _, ground in BOARDS.values():
            colours['sign_' + ground] = COLOURS[ground]
    paints = {name: studio.paint(name, color, roughness=0.65) for name, color in colours.items()}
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
                    station=station.station, station_hall=lambda m: station.station(m, 'hall'),
                    station_steps=lambda m: station.station(m, 'steps'),
                    viaduct=station.viaduct, viaduct_span=lambda m: station.viaduct(m, False),
                    bank=bank, office=office, penthouse=penthouse, rowhouse=rowhouse,
                    tower=tower, spire=spire, west=lambda m: tower(m, True), terrace=lambda m: rowhouse(m, cafe),
                    hall=hall, lantern=lantern, gate=gate, annex=annex, civic=civic, corner=corner, nave=nave, steeple=steeple,
                    mezzanine=lambda m: annex(m, 1), works=lambda m: rowhouse(m, warehouse, mill),
                    flats=tenement, balcony=balcony, loft=loft,
                    mansard=lambda m: roofs.mansard(m, swatch=m.swatch),
                    tar=roofs.tar, pitched=lambda m: roofs.pitched(m, street=True),
                    **cutaways.BUILDERS)
    builders.update(surfaces.BUILDERS)
    builders.update({name: surfaces.BUILDERS[surfaces.base(name)] for name in layout.MODULES
                     if name not in builders and surfaces.is_ground(name)})
    previews = {
        'model': [('shop', 0), ('storey', 2), ('storey', 4), ('attic', 6), ('roof', 7)],
        'model-259': [('station', 0)],
        'model-282': [('station_hall', 0)],
        'model-283': [('station_steps', 0)],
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
    if damage_only:
        from buildings import damage, damage_layout
        paints['opening'] = damage.opening()
        renders = list(damage_layout.renders())
        previews = {}
    elif shopfronts:
        font = bpy.data.fonts.load(str(shop_font.resolve()))
        signs = {trade: sign_mesh(font, word) for trade, (word, _) in BOARDS.items()}
        renders = [row for trade in layout.TRADES for row in layout.shop_renders(trade)]
        previews = {}
    else:
        renders = [*layout.renders(), *layout.palette_renders(), *layout.facade_renders(), *layout.style_renders()]
    names = [name for name, _, _ in renders]
    unknown = set(selected) - set(names) - previews.keys()
    if unknown:
        raise ValueError(f'unknown modules: {unknown}')
    if blends is not None:
        for name in selected or (*names, *previews):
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

    for name, part, variant in renders:
        if selected and name not in selected:
            continue
        continuous = surfaces.is_ground(part) or part.startswith(('station', 'viaduct')) or part in ('nave', 'steeple')
        light_distance(15 if continuous else 1)
        module = Module()
        module.swatch = name.startswith('swatch-')
        if shopfronts:
            module.trade = name.split('-')[1]
            index, module.facade = divmod(variant, len(facades.SCHEMES))
            module.style = styles.STYLES[index] if index else None
        elif name.startswith('style-'):
            index, module.facade = divmod(variant, len(facades.SCHEMES))
            module.style = styles.STYLES[index]
        elif name.startswith('facade-'):
            module.facade = variant
        else:
            module.variant = variant
        if surfaces.is_ground(part):
            module.cells = tuple(layout.cells(part))
        if damage_only:
            damage.build(module, part, builders, allowance)
        else:
            builders[part](module)
            (cutaways.allowance if part in cutaways.BUILDERS else allowance)(module, part)
        if shopfronts:
            vertices, faces = signs[module.trade]
            start = len(module.vertices)
            module.vertices.extend(vertices)
            module.faces.extend(tuple(start+i for i in face) for face in faces)
            module.inks.extend(['siding_white']*len(faces))
        obj = module.finish(name, paints)
        # Plain pavement cells interrupt the station grid. Don't bake a
        # deck shadow that would stop abruptly at those cell boundaries.
        # The viaduct ground joins the station's, with the same lighting.
        if part.startswith(('station', 'viaduct')):
            obj.visible_shadow = False
        height = damage_layout.height(part) if damage_only else layout.height(part)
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
    parser.add_argument('--shop-font', type=Path, help='external League Gothic font for --shopfronts (see THIRD_PARTY.md)')
    kit = parser.add_mutually_exclusive_group()
    kit.add_argument('--shopfronts', action='store_true', help='render the separate trade kit instead')
    kit.add_argument('--damage', action='store_true', help='render the separate damage kit instead')
    kit.add_argument('--facades-only', action='store_true', help='add the optional street dressings to an existing kit')
    args = parser.parse_intermixed_args(sys.argv[sys.argv.index('--') + 1:])
    if args.shopfronts != (args.shop_font is not None):
        parser.error('--shopfronts and --shop-font must be used together')
    if args.facades_only:
        if args.damage or args.names:
            parser.error('--facades-only requires the main kit and no module names')
        args.names = [name for name, _, _ in (*layout.facade_renders(), *layout.style_renders())]
    main(args.output.resolve(), args.names, args.save_blends.resolve() if args.save_blends else None,
         args.damage, args.shopfronts, args.shop_font)
