# SPDX-License-Identifier: GPL-3.0-or-later
"""Standalone tab study. Blender 5.2: run headless with -- OUT, then use tab_print.py.

The lens sees the front of the portrait and two sheets of Grease Pencil artwork.
Coordinates on the sheets run right and down from their upper left corner.
"""
from math import cos, sin, tau
from pathlib import Path
import sys

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from portraits import render as portrait
from vehicles.render import remove_stamps


class Sheet:
    """An unlit drawing. Each closed shape gets its own fill group in Blender 5.2."""
    def __init__(self, name, depth):
        self.data = bpy.data.grease_pencils.new(name)
        self.data.stroke_depth_order = '3D'
        obj = bpy.data.objects.new(name, self.data)
        bpy.context.scene.collection.objects.link(obj)
        layer = self.data.layers.new(name, set_active=True)
        layer.use_lights = False
        self.drawing = layer.frames.new(1).drawing
        self.depth = depth
        self.inks = {}

    def mark(self, points, colour, width, fill=None):
        def rgba(code):
            return (*((v / 255) ** 2.2 for v in bytes.fromhex(code)), 1)

        key = colour, fill
        if key not in self.inks:
            material = bpy.data.materials.new('Ink ' + colour)
            bpy.data.materials.create_gpencil_data(material)
            ink = material.grease_pencil
            ink.color = rgba(colour)
            if fill:
                ink.fill_color = rgba(fill)
            self.inks[key] = len(self.data.materials)
            self.data.materials.append(material)
        self.drawing.add_strokes([len(points)])
        stroke = self.drawing.strokes[-1]
        stroke.material_index = self.inks[key]
        if fill:
            stroke.cyclic = True
            stroke.fill_id = len(self.drawing.strokes)
        # Give each mark a little clearance over the previous one.
        self.depth -= .04
        for point, (x, y) in zip(stroke.points, points):
            point.position = (x, self.depth, -y)
            point.radius, point.opacity = width / 2, 1

    def block(self, left, top, right, bottom, colour):
        self.mark([(left, top), (right, top), (right, bottom), (left, bottom)], colour, .05, colour)


def accountant():
    m = portrait.Model()
    skin, silver, frame = 'e7a781', 'fff9e9', '623e2a'
    front = portrait.sculpt(m, skin, False, 2, 1, True)
    portrait.eyes(m, 1, False, '756961', skin, front)
    portrait.mouth(m, 0, False, silver, skin, front)
    for s in (-1, 1):
        # A high forehead, soft white tufts over each ear and a part at the temple.
        m.bead('b7b3aa', 15*s, 2, 54, 4, 14, 11)
        m.bead(silver, 16*s, -4, 54, 3.8, 7, 9.8)
        m.bead('d6d3c6', 14*s, -4, 60, 3, 6, 4.7)
        for i in range(8):
            m.cord(silver, [(s*(10+i*.5), -8, 64-i), (s*16, -9, 63-i*1.3),
                            (s*19, -6, 60-i*1.5), (s*(21-i*.18), -4, 56-i*1.53)],
                   [.3, 1.16, 1.25, .12])
        # Low round rims. Keep a glint on each, without covering the iris.
        def rim(t):
            return (s*7.1 + 6*cos(t), -19, 45 + 5.7*sin(t))
        m.cord(frame, [rim(i*tau/48) for i in range(49)], .88)
        m.cord(frame, [(s*13, -19, 46), (s*17, -7, 49), (s*18, 1, 51)], .84)
        m.cord('fffbe8', [(x, y-1, z) for x, y, z in (rim(t) for t in (1.1, 1.5, 2, 2.55))], .64)
        m.cord('fff7dc', [(s*7-4.2, -19, 44), (s*7-2.6, -19, 48)], [.42, .9])
    m.cord(frame, [(-2, -19, 46), (0, -21, 47.5), (2, -19, 46)], .88)
    portrait.wardrobe.jacket(m, 6)
    portrait.wardrobe.tie(m, 2)
    # Extend the far shoulder under the first sheaf, below the lapel.
    m.vertices = [(x+max(0, x-22)*.68, y, z-min(4, max(0, x-32)*.5)) for x, y, z in m.vertices]
    obj = m.place(18.8)
    obj.location.z = -48.5
    obj.rotation_euler = (-.015, -.035, .30)
    obj.scale = (.55, .55, .55)


def grid(p):
    p.block(-2, -2, 87, 51, 'dacfba')
    shades = ('d0c5b0', 'c6bba8', 'bfb39f', 'b4a897', 'a89b8f', '998a80', '8e7e76', '83746a')
    for i, tint in enumerate(shades):
        p.block(0, 16+i*4, 85, 20+i*4, tint)
    for x in range(5, 85, 4):
        p.mark([(x, 1), (x, 48)], '807a68', .49 if x % 16 == 5 else .38)
    for y in range(5, 49, 4):
        p.mark([(1, y), (84, y)], '807a68', .49 if y % 16 == 5 else .38)
    path = [(2, 21), (15, 17), (25, 18), (39, 12), (48, 18), (54, 7),
            (59, 19), (64, 11), (70, 20), (81, 7)]
    p.mark([(x+.35, y+.5) for x, y in path], 'ac2018', 1.36)
    p.mark(path, 'e52218', 1.06)


def dollar(p):
    # The sign is drawn with a chisel-shaped highlight and an offset shadow.
    def stroke(shape, ink, width):
        p.mark([(39+.84*(x-39)+.12*(16-y), 16+.81*(y-16)) for x, y in shape], ink, width*.87)

    stem = [(39, 6), (39, 27)]
    curve = [(45, 11.7), (43, 9.7), (40, 9), (36, 9.4), (33.8, 11), (33.5, 13),
             (34.7, 14.8), (37, 15.8), (42, 17.2), (44.4, 18.6), (45, 20.5),
             (44, 22.6), (41.5, 24), (37, 24), (34, 23), (32.8, 21.3)]
    for dx, dy, ink, weight in ((.9, 1, '7a5330', 5.7), (0, 0, '482915', 5.3),
                                (0, 0, 'e5ad23', 3.6), (-.45, -.56, 'ffeb56', 2.1)):
        for shape in (stem, curve):
            stroke([(x+dx, y+dy) for x, y in shape], ink, weight * (.68 if shape is stem else 1))
    for fleck in ([(34, 11), (36, 9.3), (38, 9)], [(34, 21), (36, 22.5)], [(41, 17), (43, 18)]):
        stroke(fleck, 'ffffcd', .92)


def ledger(p, x, y, tilt, width, heading):
    """A sheaf of ruled accounts with a total and a turned-down corner."""
    def pen(points, colour, weight, fill=None):
        p.mark([(x+u*cos(tilt)-v*sin(tilt), y+u*sin(tilt)+v*cos(tilt)) for u, v in points],
               colour, weight, fill)

    w = width
    for i, tint in ((3, 'a88a63'), (1.45, 'd4b88a')):
        pen([(-i, i), (w-i, i), (w-i, 34), (-i, 34)], '604d3d', .7, tint)
    pen([(0, 0), (w-4, 0), (w, 4), (w, 34), (0, 34)], '574339', .94, 'fff6d9')
    pen([(w-4, 0), (w, 4), (w-4, 4)], '846b54', .64, 'ccb697')
    pen([(2.5, 3), (w-8, 3)], heading, 1.34)
    for i, length in enumerate((8, 5, 7, 5, 9, 7)):
        v = 6 + i*3.3
        pen([(1, v+1.15), (w-1, v+1.15)], 'a9a599', .47)
        pen([(2, v), (length, v-.13)], '554138', .87)
        pen([(w-7+i % 3, v), (w-2, v)], heading if i == 2 else '514740', .93)
    pen([(w-9, 4), (w-9, 27)], 'ae4731', .71)


def bezel(p):
    # Draw the lip in front of the shoulders and the papers, not under them.
    p.block(0, 0, 5, 4, '38231e')
    p.block(80, 0, 85, 4, '38231e')
    for a, ink, width in ((2, '38231e', 4.1), (2, 'ae291f', 2.7), (1.6, 'e94b32', 1.12)):
        p.mark([(a, 51), (a, 5), (a+1, 2.8), (5, a), (80, a), (84-a, 2.8),
                (85-a, 5), (85-a, 51)], ink, width)
    p.mark([(3.5, 46), (3.5, 5), (5.5, 3.5), (79, 3.5)], 'fff5d9', 1.12)
    p.block(0, 46.4, 85, 49, '35251e')
    p.block(1, 46.8, 84, 48.4, 'c03322')
    p.mark([(3, 47), (82, 47)], 'ff9b63', .62)


def main(out):
    scene = portrait.studio.init()
    scene.camera.location = (42.5, -220, -24.5)
    scene.camera.data.ortho_scale = 85
    scene.render.resolution_x, scene.render.resolution_y = 680, 392
    scene.cycles.samples = 48
    # Without the depth pass the background ink can cover the bust in Cycles.
    scene.view_layers[0].use_pass_z = True
    back, front = Sheet('Graph paper', 28), Sheet('Ledger and rim', -32)
    grid(back)
    accountant()
    ledger(front, 42.5, 29, -.16, 23, '815328')
    ledger(front, 58, 22, .19, 24, 'a43021')
    dollar(front)
    bezel(front)
    for sheet in (back, front):
        sheet.drawing.tag_positions_changed()
    out.mkdir(parents=True, exist_ok=True)
    path = out / 'accountant.png'
    scene.render.filepath = str(path.resolve())
    bpy.ops.render.render(write_still=True)
    remove_stamps(path)


if __name__ == '__main__':
    main(Path(sys.argv[sys.argv.index('--')+1]))
