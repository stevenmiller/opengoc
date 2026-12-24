# SPDX-License-Identifier: GPL-3.0-or-later
"""Layers for the application mark: a felt hat, a brass ring and the evening skyline.

blender -b --factory-startup -t 2 --python-exit-code 1 -P logo.py -- OUT [layer ...] [--draft]
Every layer is one square picture on the same centre; tools/generate_icons.py puts them together.
"""
from math import pi
from pathlib import Path
from random import Random
import sys

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from office import props as t
from office.props import B, G, M, area, kit, ring
from launcher.render import fedora


def studio():
    scene = kit.rig()
    scene.world.color = (.17, .19, .24)
    scene.cycles.max_bounces = 5
    scene.view_settings.exposure = 0
    kit.camera((0, -10, 2.3), (0, 0, .0), 50)
    scene.camera.data.type = 'ORTHO'
    scene.camera.data.ortho_scale = 2.56
    scene.render.film_transparent = True
    scene.render.image_settings.color_mode = 'RGBA'
    t.prepare()
    area((-3.6, -4.2, 4.6), (0, 0, .1), 330, (1, .86, .66), 1.7)
    area((3.8, -2.6, 1.2), (0, 0, .1), 95, (.52, .68, 1), 1.8)
    area((1.2, 3.4, 3.6), (0, 0, .3), 300, (1, .68, .40), 1.6)
    return scene


def hat_layer():
    root = G(None, 0, 0, -8)
    root.rotation_euler = (.02, -.15, 0)
    fedora(root, 0, 0, 1.0, 'd8ccb0', '9c211b', (13, 42)).scale = (.92,)*3


def ring_layer():
    # A stepped brass rim, turned to face the camera.
    root = G(None)
    root.rotation_euler.x = pi/2 - .226
    for r, width, z, mat in ((118, 5.5, 0, t.gold), (110.5, 2.6, 1, M('2a1d12', .4)), (107, 1.8, 2, t.gold)):
        ring(root, 0, 0, z, r, width, mat)


def skyline_layer():
    scene = bpy.context.scene
    scene.render.film_transparent = False
    for ob in list(scene.objects):
        if ob.type == 'LIGHT':
            bpy.data.objects.remove(ob)
    rng = Random(12)
    for i in range(80):
        k = i/79
        stops = ((239, 150, 78), (158, 92, 98), (30, 40, 78))
        a, b, u = (stops[0], stops[1], k*2) if k < .5 else (stops[1], stops[2], k*2-1)
        rgb = bytes(round(x+(y-x)*u) for x, y in zip(a, b))
        B(None, 0, -200, -75+i*2.6, 400, 4, 2.7, M(rgb.hex(), light=1.0))
    B(None, 0, -190, -110, 400, 4, 150, M('1a2036', light=.8))
    for row, y, tone, count, step in ((0, -120, '3a3f62', 9, 32), (1, -60, '181f33', 8, 37)):
        for i in range(count):
            x = (i-(count-1)/2)*step + rng.uniform(-4, 4)
            mid = 1-abs(x)/170
            top = (16 + 62*mid*rng.uniform(.6, 1.08)) if row == 0 else (-6 + 32*rng.uniform(.3, 1))
            w = rng.uniform(22, 29)
            mat = M(tone, .9, light=.9)
            B(None, x, y, (top-190)/2, w, 20, top+190, mat)
            if row == 0:
                for j in range(3):
                    B(None, x, y, top+3+j*6, w*(.72-.22*j), 14, 6, mat)
                B(None, x, y, top+26, 1.6, 2, 18, mat)
            for a in range(-1, 2):
                for b in range(24):
                    if rng.random() < .34:
                        B(None, x+a*w*.27, y+11, top-9-b*9, 3.4, 1, 5, M('ffcb80', light=1.6))


LAYERS = {'ring': ring_layer, 'skyline': skyline_layer, 'hat': hat_layer}
if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--')+1:]
    draft = '--draft' in args
    folder, *names = [a for a in args if a != '--draft']
    folder = Path(folder).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    for name in names or LAYERS:
        scene = studio()
        LAYERS[name]()
        scene.render.resolution_x = scene.render.resolution_y = 1024
        scene.render.resolution_percentage = 50 if draft else 100
        scene.cycles.samples = 12 if draft else 48
        path = folder / f'{name}.png'
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        kit.motor.remove_stamps(path)
