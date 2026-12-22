# SPDX-License-Identifier: GPL-3.0-or-later
"""Original mixed-media inserts for the optional interface studio (Blender 5.2).

Run with -- STUDIO [group ...]. A set is photographed once for both books.
The camera faces +Y. Front and back sheets are unlit Grease Pencil drawings.
"""
from math import cos, sin, tau
from pathlib import Path
import sys

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
from accountant import Sheet, accountant, bezel, dollar, grid, ledger, portrait, remove_stamps

import hardware

INK, PAPER, GOLD, RED = '312327', 'ffefc3', 'efb944', 'ce291f'
BLUE, LIGHT, WINE, DARK = '5a7985', 'e2ebe8', '73362f', '202739'


class Pen(Sheet):
    def line(self, colour, width, *points):
        self.mark(points, colour, width)

    def shape(self, fill, *points, ink=INK, weight=1):
        self.mark(points, ink, weight, fill)

    def oval(self, x, y, w, h, fill, ink=INK, weight=1):
        points = [(x+w*cos(i*tau/36), y+h*sin(i*tau/36)) for i in range(36)]
        self.mark(points, ink, weight, fill)

    def box(self, x, y, w, h, fill, ink=INK, weight=1):
        self.shape(fill, (x, y), (x+w, y), (x+w, y+h), (x, y+h), ink=ink, weight=weight)


def waves(m):
    """Short chestnut finger waves tucked behind the ear."""
    m.loft('4f2920', [(29, 7, 5, 11), (35, 17, 9, 11), (51, 20, 12, 8),
                      (62, 19, 16, 4), (70, 15, 14, 2), (75, 7, 7, 2), (75, .1, .1, 2)])
    for j in range(3):
        m.cord(('6a3624', '87472b', '61321e')[j],
               [(-17, -4, 49+j*3), (-16, -12, 58+j*3), (-8, -16, 60+j*4),
                (2, -17, 64+j*3), (9, -13, 67+j*2), (15, -7, 61+j*2)],
               [3, 4, 4, 4, 3, 2])
    for sign in (-1, 1):
        m.cord('63341f', [(13*sign, -8, 63), (17*sign, -7, 55), (17*sign, -1, 47),
                          (18*sign, 4, 37), (16*sign, 4, 34)], [5, 4, 3, 4, 2])
        m.bead('ffdb92', 16*sign, -5, 38, 1.8, 1.8, 2.2)


def sitter(x, bottom, scale, k, turn=0, depth=0, hat=True, woman=False):
    m = portrait.Model()
    skin = ('e0a67d', 'b67a57', 'edb48a', 'a1694a', 'e3a271')[k % 5]
    hair = '4f2920' if woman else portrait.HAIR[k % 6]
    front = portrait.sculpt(m, skin, woman, int(k % 2), k % 5, k % 2)
    portrait.eyes(m, 4 if woman else k % 4, woman, hair, skin, front)
    portrait.mouth(m, k % 4, woman, hair, skin, front)
    if woman:
        waves(m)
    elif not hat:
        portrait.coiffure(m, k, woman, hair)
    else:
        m.loft(hair, [(30, 8, 4, 10), (40, 16, 10, 8), (57, 17, 14, 6)])
        for sign in (-1, 1):
            m.bead(hair, sign*16, -3, 52, 1.75, 6, 6)
        portrait.wardrobe.hat(m, k)
    portrait.wardrobe.jacket(m, k, dress=woman)
    portrait.wardrobe.tie(m, k, scarf=woman)
    obj = m.place(x)
    obj.location.y, obj.location.z = depth, -bottom
    obj.scale = (scale,)*3
    obj.rotation_euler.z = turn
    return obj


def crew(b, p):
    b.block(-1, -1, 86, 51, 'c7b28a')
    for i in range(7):
        b.box(i*14, 9+i%3*7, 12, 41, '908272', '9a886a')
    sitter(16, 49, .49, 4, .42, 12)
    sitter(68, 49, .49, 6, -.48, 12)
    sitter(41, 51, .56, 0, .14, -15)


def accounts(b, p):
    grid(b)
    accountant()
    ledger(p, 42.5, 29, -.16, 23, '815328')
    ledger(p, 58, 22, .19, 24, 'a43021')
    dollar(p)


def scales(b, p):
    b.block(-1, -1, 86, 51, '684550')
    for x in range(4, 85, 7):
        b.block(x, 0, x+2, 49, '784f53')
    sitter(18, 50, .52, 2, .39, woman=True)
    hardware.balance()


def rivals(b, p):
    b.block(0, 0, 85, 49, 'b4774b')
    b.shape('799bac', (0, 0), (45, 0), (40, 49), (0, 49))
    sitter(34.5, 51, .53, 0, -1.22, -11)
    sitter(50, 51, .53, 4, 1.22, 11)
    # A white dove with an olive sprig, opposite a raised dagger.
    p.shape(LIGHT, (10, 18), (11, 10), (14, 6), (16, 14), (15, 18))
    p.shape('fffde4', (6, 25), (10, 18), (6, 15), (5, 8), (9, 12), (13, 14), (16, 13),
            (19, 13), (20, 17), (17, 20), (13, 21), (10, 25), (9, 23), weight=.8)
    p.line('9d9989', .75, (7, 14), (11, 17), (14, 17))
    p.shape(GOLD, (20, 15), (23, 17), (20, 17), weight=.5)
    p.oval(17.5, 15.5, .61, .61, INK, weight=.4)
    p.line('34472a', 1.12, (21, 17), (22, 22), (19, 24))
    p.line('91ac4b', 1.9, (22, 21), (25, 19))
    from controls import solid
    solid(hardware.blade, 73, 24, .82, .32)


def press(b, p):
    b.block(-1, -1, 86, 51, '5d4033')
    # Fanned bundles and a folded broadsheet leaning into the gutter.
    for j, ink in enumerate(('b8996b', 'dac599', 'f5e5bc')):
        p.shape(ink, (1, 41-j*3), (25, 13-j*3), (53, 20-j*3), (31, 52), (0, 52))
    for j in range(9):
        for x in (27, 40):
            p.line('615348', 1.2, (x-2*j, 12+3*j), (x+9-2*j, 14+3*j))
    for x, shade in ((6, 'b79870'), (3, 'd9bf92'), (0, 'fff1cf')):
        p.shape(shade, (32+x, 8), (75+x, 3+x), (82+x, 44), (38+x, 49))
    words = ('40000545 0232', '0045 4005', '0040 2025', '050030422303 2345', '052045 1333')
    for i, letter in enumerate(words):
        for run in letter.split():
            p.line(INK, 1.65, *((36+7.5*i+int(u)+.16*int(v), 11-i*.81+1.24*int(v))
                                 for u, v in zip(run[::2], run[1::2])))
    p.line(INK, 1.4, (36, 20), (75, 15.5))
    p.shape(BLUE, (39, 23), (57, 21), (59, 33), (41, 35))
    for x, h in ((42, 7), (46, 10), (50, 6), (54, 9)):
        p.line(DARK, 3.5, (x, 33), (x, 34-h))
        p.line(PAPER, 1, (x, 33-h), (x, 35-h))
    for j in range(8):
        y = 21+j*3
        p.line(INK, 1, (61+j*.5, y), (75+j*.4, y-1.6))
        if j >= 6:
            p.line(INK, 1, (43, y+1.8), (59, y))


def chart(b, p):
    b.block(0, 0, 85, 49, 'd8d0b1')
    for i in range(5):
        b.line('908e77', .6, (0, 7+8*i), (85, 7+8*i))
    for i, top in enumerate((35, 28, 31, 22, 14)):
        x = 9+14*i
        p.box(x, top, 10, 44-top, RED)
        p.line(PAPER, 1, (x+1, 43), (x+1, top+1), (x+8, top+1))
    path = [(7, 28), (26, 14), (40, 21), (68, 8)]
    p.line(INK, 4.6, *path)
    p.line(GOLD, 2.8, *path)
    p.shape(GOLD, (62, 6), (74, 6), (68, 14))


def plan(b, p):
    # A rotated crop of our actual plan meshes. The district is invented:
    # no map, screenshot, installed artwork or generated pack is needed.
    from buildings import overhead
    b.block(-1, -1, 86, 51, '383630')
    paints = overhead.paints_for()
    angle, side = .32, 25
    for j, row in enumerate(((1, 3, 16, 2), (17, 15, 8, 18), (15, 2, 5, 17))):
        for i, kind in enumerate(row):
            m = overhead.Top()
            overhead.plan_piece(m, kind)
            # Ground planes extend under adjoining cells in the full view;
            # trim that bleed so it cannot spill across the narrower streets.
            edge = 48*overhead.XY
            m.vertices = [(max(-edge, min(x, edge)), max(-edge, min(y, edge)), z)
                          for x, y, z in m.vertices]
            obj = m.finish('Block', paints)
            u, v = (i-1.5)*side, (j-1.23)*side
            obj.location = (42+u*cos(angle)-v*sin(angle), 0, -24+u*sin(angle)+v*cos(angle))
            obj.rotation_euler = (tau/4, -angle, 0)
            obj.scale = ((side-3)/(96*overhead.XY),)*3


def files(b, p):
    b.block(0, 0, 85, 49, '6e4736')
    hardware.strongbox()
    ledger(p, 50, 8, .12, 30, WINE)
    p.shape(WINE, (67, 32), (72, 44), (74, 39), (80, 40), (75, 30))
    p.oval(69, 29, 7, 7, RED)
    p.oval(69, 29, 4, 4, WINE, 'ff9771')
    p.line(GOLD, 1.5, (67, 29), (69, 31), (72, 27))


TABS = (crew, accounts, scales, rivals, press, chart, plan, files)


def photograph(scene, out, name, draw, width=85, height=49):
    scene.camera.location = (width/2, -220, -height/2)
    scene.camera.data.ortho_scale = max(width, height)
    scene.render.resolution_x, scene.render.resolution_y = width*8, height*8
    fixed = set(scene.objects)
    back, front = Pen('Paper', 45), Pen('Ink', -45)
    draw(back, front)
    for sheet in (back, front):
        sheet.drawing.tag_positions_changed()
    path = out / (name + '.png')
    scene.render.filepath = str(path.resolve())
    bpy.ops.render.render(write_still=True)
    remove_stamps(path)
    for obj in set(scene.objects) - fixed:
        data = obj.data
        bpy.data.objects.remove(obj, do_unlink=True)
        if data is None:
            continue  # An empty used to pose a group of props.
        if isinstance(data, bpy.types.Mesh):
            bpy.data.meshes.remove(data)
        elif isinstance(data, bpy.types.Light):
            bpy.data.lights.remove(data)
        elif isinstance(data, bpy.types.Curve):
            bpy.data.curves.remove(data)
        else:
            bpy.data.grease_pencils.remove(data)


def main(out, groups):
    scene = portrait.studio.init()
    scene.cycles.samples = 48
    scene.view_layers[0].use_pass_z = True
    out.mkdir(parents=True, exist_ok=True)
    if not groups or 'tabs' in groups:
        for i, draw in enumerate(TABS):
            def tab(b, p):
                draw(b, p)
                bezel(p)
            photograph(scene, out, f'tabs-{i}', tab)
    if not groups or 'controls' in groups:
        from controls import control
        for i in range(34):
            photograph(scene, out, f'controls-{i}', lambda b, p: control(i, b, p, sitter), 40, 40)
    if not groups or 'marks' in groups:
        from listeners import mark
        for i in range(3):
            photograph(scene, out, f'marks-{i}', lambda b, p: mark(i, b, p, sitter), 40, 40)
    if not groups or 'attributes' in groups:
        from attributes import KEYS, lighting
        with lighting(scene) as reset:
            for i, scenery in enumerate(KEYS):
                reset()
                photograph(scene, out, f'attributes-{i}', scenery, 40, 40)
    if not groups or 'profiles' in groups:
        from listeners import listener
        for i in range(12):
            photograph(scene, out, f'profiles-{i}', lambda b, p: listener(i, b, p, sitter), 34, 56)
    if not groups or 'actions' in groups:
        from actions import action, avenue
        for group, draw, count in (('actions', action, 8), ('avenue', avenue, 9)):
            for i in range(count):
                photograph(scene, out, f'{group}-{i}', lambda b, p: draw(i, b, p, sitter), 40, 40)
    if not groups or 'reports' in groups:
        from reports import report, tender
        for group, draw, count in (('reports', report, 8), ('tender', tender, 7)):
            for i in range(count):
                photograph(scene, out, f'{group}-{i}', lambda b, p: draw(i, b, p, sitter), 40, 40)


if __name__ == '__main__':
    folder, *selection = sys.argv[sys.argv.index('--')+1:]
    main(Path(folder) / 'mixed', selection)
