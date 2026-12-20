# SPDX-License-Identifier: GPL-3.0-or-later
"""Render the original office backgrounds. Run with Blender in factory mode.

blender -b --factory-startup -t 2 --python-exit-code 1 -P render.py -- OUT [page ...]
"""

import sys
from math import cos, pi, sin, tau
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from office import props as t
from office.props import B, C, G, M, P, T, area, kit, ring

COLT = Path(__file__).resolve().parents[1] / 'third_party' / 'colt-1911'


def sidearm(parent, x, y, angle, scale):
    """Lay the credited shop model flat, keeping the old slide's length and top edge."""
    if not COLT.is_dir():
        from office.sidearm import sidearm as original
        return original(parent, x, y, angle, scale)

    from gunshop import maps
    before = set(bpy.context.scene.objects)
    bpy.ops.wm.fbx_import(filepath=str(COLT / 'colt.fbx'))
    model, = (ob for ob in bpy.context.scene.objects if ob not in before and ob.type == 'MESH')
    maps(model, COLT / 'maps.zip', ('BaseColor', 'Roughness', 'Metallic', 'Normal'))
    bpy.context.view_layer.update()
    flat = Matrix.Rotation(-pi / 2, 4, 'X') @ model.matrix_world
    points = [flat @ v.co for v in model.data.vertices]
    low, high = (Vector(map(f, zip(*points))) for f in (min, max))
    factor = 1.86 / (high.x - low.x)
    offset = Vector((-.96, .21, 0)) - factor * Vector((low.x, high.y, low.z))
    group = G(parent, x, y, .3, angle)
    group.scale = (scale,) * 3
    model.parent = group
    model.matrix_basis = Matrix.Translation(offset) @ Matrix.Scale(factor, 4) @ flat
    return group


def writing(p, x, y, a):
    g = G(p, x, y, 0, a)
    B(g, 0, 0, 4, 174, 214, 8, "532823", 3)
    B(g, -69, 0, 9, 4, 203, 1, t.gold)
    B(g, 0, -47, 9, 101, 36, 2, t.bronze, 0.87)
    B(g, 0, -47, 10, 93, 29, 1, "341719")
    T(g, 0, -47, 11, "JOURNAL", 13, t.gold)
    for v in (-1, 1):
        P(g, [(-77, v * 97, 8.6), (78, v * 97, 8.6), (78, v * 64, 8.6)], 0.73, t.gold)


def envelope(p, x, y, a):
    g = G(p, x, y, 0, a)
    B(g, 0, 0, 1, 142, 78, 2, "cabe96", 0.8)
    P(g, [(-70, -38, 2.1), (0, 12, 2.1), (70, -38, 2.1)], 0.63, "9a7949")
    C(g, 0, 9, 2, 10, 4, "951321", 1.25)
    ring(g, 0, 9, 6, 7, 0.76, "60121a")
    T(g, 0, 9, 6, "G", 11, t.gold)


def watch(p, x, y, a):
    q = G(p, x, y, 0, a)
    C(q, 0, 0, 0, 35, 9, t.gold, 4)
    C(q, 0, 0, 8, 31, 2, t.cream, 0.9)
    ring(q, 0, 0, 10, 31, 1.4, t.gold)
    ring(q, 0, -43, 6, 8, 1.45, t.gold)
    B(q, 0, -36, 5, 8, 10, 8, t.gold, 2)
    for j in range(12):
        b = j * tau / 12
        T(q, 24 * sin(b), -24 * cos(b), 10.25, j or 12, 6, t.black, b)
    B(q, 6, -6, 10.85, 2, 20, 1, t.black, 0.3, 0.77)
    B(q, -2, -12, 11.4, 1.4, 28, 1, t.black, 0.3, -0.18)
    C(q, 0, 0, 11, 2, 2, t.gold)
    for i in range(30):
        ring(q, 2 + 4 * i, -49 - 15 * sin(i / 6) - i, 2, 3.4, 1, t.gold)


def play(p, x, y, a, n=4):
    q = G(p, x, y, 0, a)
    q.scale = (0.83,) * 3
    t.card(q, 0, 0, 0.02, 0, "A", False)
    t.card(q, 35, -8, 0.31, 1.6, 5, True)
    t.chips(q, 76, 31, n, "922523")
    t.chips(q, 107, 8, max(1, n - 2), "161923")


def rig(label):
    s = kit.rig()
    s.world.color = (0.1, 0.132, 0.2)
    s.cycles.samples = 16
    s.cycles.max_bounces = 5
    s.render.resolution_x = 800
    s.render.resolution_y = 600
    s.view_settings.exposure = -0.45
    kit.camera((0, -3.5, 12), (0, 0, 0), 50)
    s.camera.data.type = "ORTHO"
    s.camera.data.ortho_scale = 6.4
    t.prepare()
    area((-3.7, 1.3, 4.5), (0, 0, 0), 125, (1, 0.8, 0.56), 2.8)
    area((3.6, -1.1, 3.6), (0, 0, 0), 115, (0.64, 0.8, 1), 2.15)
    area((0.5, 4.7, 2), (0, 0, 0), 130, (1, 0.59, 0.29), 2)
    # Narrow strips between Venetian blinds above the table. Invisible to the camera.
    sun = bpy.data.lights.new("Sun", "SUN")
    sun.energy = 10
    sun.color = (1, 0.74, 0.43)
    sun.angle = 0.047
    ob = bpy.data.objects.new("Sun", sun)
    bpy.context.collection.objects.link(ob)
    ob.rotation_euler = Vector((0.41, -0.52, -1)).to_track_quat("-Z", "Y").to_euler()
    for i in range(-5, 7):
        slat = B(None, -95, -150 + 98 * i, 285, 1600, 48, 3, "442d22", 0, -0.19)
        slat.visible_camera = False
        slat.visible_glossy = False
    p = G(None, -320, -240)
    B(p, 320, 240, -11, 960, 800, 22, t.walnut, 0, -0.08)
    ink = {
        "load": "42281d",
        "hall": "4c2020",
        "scene-select": "1f3935",
        "advanced": "44251b",
        "game-options": "3a2922",
    }.get(label, "24312c")
    B(p, 320, 231, 1.5, 444, 377, 3, M(ink, 0.52, 0, 0, 117), 1.4)
    P(p, [(108, 53, 3.28), (532, 53, 3.28), (532, 409, 3.28), (108, 409, 3.28)], 1.25, t.gold, True)
    return s, G(p, z=3.2)


def scene(output, label):
    s, p = rig(label)
    if label == "main":
        t.lamp(p, 99, 43)
        t.telephone(p, 563, 123, -0.2)
        t.cash(p, 78, 174, 0.22)
        t.cash(p, 86, 171, 0.07, 16)
        t.ledger(p, 562, 395, -0.19)
        sidearm(p, 113, 381, -0.32, 0.91)
        play(p, 94, 271, -0.36)
    elif label == "new-game":
        t.lamp(p, 105, 42)
        t.telephone(p, 569, 109, 0.12)
        t.cash(p, 142, 174, 0.16)
        t.cash(p, 161, 177, -0.04, 16)
        t.ledger(p, 575, 369, -0.16)
        sidearm(p, 128, 369, -0.23, 0.8)
        play(p, 363, 405, -0.18, 3)
    elif label == "details":
        t.lamp(p, 111, 48)
        t.ledger(p, 539, 174, 0.19)
        envelope(p, 91, 214, -0.2)
        watch(p, 452, 320, 0.17)
        t.cash(p, 579, 389, 0.3)
        play(p, 97, 366, -0.4, 3)
    elif label == "scene-select":
        t.lamp(p, 46, 65)
        t.ledger(p, 154, 368, -0.18)
        writing(p, 501, 343, 0.18)
        envelope(p, 318, 352, 0.08)
        watch(G(p, z=10), 543, 407, -0.4)
    elif label == "advanced":
        t.lamp(p, 60, 37)
        t.telephone(p, 562, 107, -0.07)
        t.ledger(p, 570, 351, 0.16)
        writing(p, 66, 303, -0.18)
        watch(G(p, z=10), 111, 348, 0.27)
    elif label == "game-options":
        t.lamp(p, 57, 27)
        t.telephone(p, 594, 99, 0.06)
        envelope(p, 107, 387, -0.15)
        t.cash(p, 535, 387, 0.11)
        t.cash(p, 518, 391, -0.17, 16)
    elif label == "load":
        t.lamp(p, 69, 43)
        writing(p, 512, 343, 0.19)
        t.cash(p, 328, 301, -0.31)
        t.cash(p, 344, 303, -0.2, 16)
        play(p, 130, 340, -0.18)
        sidearm(p, 302, 389, 0.10, 0.74)
    elif label == "hall":
        t.lamp(p, 90, 48)
        t.drink(p, 555, 102)
        t.cash(p, 113, 187, -0.1)
        watch(p, 328, 351, 0.11)
        play(p, 43, 425, -0.3, 3)
    else:
        raise ValueError(label)
    if label in ("new-game", "main"):
        kit.light((-1.54, -1.84, 1.58), 42, (1, 0.88, 0.75), 0.5, (-1.8, -1.47, 0), 1.48)
    s.render.filepath = str(output / ("office-" + label + ".png"))
    bpy.ops.render.render(write_still=True)
    kit.motor.remove_stamps(Path(s.render.filepath))


PAGES = ("main", "new-game", "details", "scene-select", "advanced", "game-options", "load", "hall")
if __name__ == "__main__":
    target, *pages = sys.argv[sys.argv.index("--") + 1 :]
    folder = Path(target).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    for page in pages or PAGES:
        scene(folder, page)
    # Keep a credit on partial refreshes: an earlier page may still use the model.
    credit = folder / 'office-credits.md'
    if COLT.is_dir():
        credit.write_bytes((COLT / 'ATTRIBUTION.md').read_bytes())
    elif not pages:
        credit.unlink(missing_ok=True)
