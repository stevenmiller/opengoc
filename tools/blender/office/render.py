# SPDX-License-Identifier: GPL-3.0-or-later
"""Render the front end backgrounds (settings.py) and the loose desk props. Run with Blender in factory mode.

blender -b --factory-startup -t 2 --python-exit-code 1 -P render.py -- OUT [page ...]
"""

import shutil
import sys
from math import cos, pi, sin, tau
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import pistol
from office import props as t, settings
from office.props import B, C, G, M, P, T, area, kit, ring


def sidearm(parent, x, y, angle, scale):
    """An army pistol on its right side, muzzle to the left. The blueing is paler than in the shop, to read in the shade."""
    group = G(parent, x, y, .3, angle)
    group.scale = (scale,) * 3
    gun = pistol.build(group, ('3b444f', '49535f'))
    gun.scale = (1.86 / pistol.LENGTH,) * 3
    gun.rotation_euler.x = -pi / 2
    gun.location = (-.03, -.42, .16)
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


def rig():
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
    ink = "24312c"
    B(p, 320, 231, 1.5, 444, 377, 3, M(ink, 0.52, 0, 0, 117), 1.4)
    P(p, [(108, 53, 3.28), (532, 53, 3.28), (532, 409, 3.28), (108, 409, 3.28)], 1.25, t.gold, True)
    return s, G(p, z=3.2)


def scene(output, label):
    """Pages that share a place share its photograph."""
    place = settings.PLACES[label]
    path = output / ("office-" + label + ".png")
    if place in taken:
        shutil.copyfile(taken[place], path)
    else:
        settings.shoot(place, path)
        taken[place] = path


taken = {}
PAGES = ("main", "new-game", "details", "scene-select", "advanced", "game-options", "load", "hall")
if __name__ == "__main__":
    target, *pages = sys.argv[sys.argv.index("--") + 1 :]
    folder = Path(target).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    for page in pages or PAGES:
        scene(folder, page)
    # No page uses a credited model now.
    if not pages:
        (folder / 'office-credits.md').unlink(missing_ok=True)
