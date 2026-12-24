# SPDX-License-Identifier: GPL-3.0-or-later
"""The desk behind the launcher's settings, laid out in the window's own logical pixels.

blender -b --factory-startup -t 2 --python-exit-code 1 -P render.py -- OUT [desk desk-mods] [--draft]
tools/make_launcher_art.py runs this and prepares the pictures for the launcher build. The sheet's place is
in crates/launcher/src/desk.rs: measure it again after moving the paper or the camera.
"""
from math import cos, pi, sin, tau
from pathlib import Path
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from loading import render as kit
from office import props as t
from office.desk_extras import rocks
from office.desk_props import notes, pen
from office.props import B, G, M, P, area


def play(p, x, y, a, n=4):
    """Two playing cards and two stacks of chips (formerly office.render.play)."""
    q = G(p, x, y, 0, a)
    q.scale = (0.83,) * 3
    t.card(q, 0, 0, 0.02, 0, "A", False)
    t.card(q, 35, -8, 0.31, 1.6, 5, True)
    t.chips(q, 76, 31, n, "922523")
    t.chips(q, 107, 8, max(1, n - 2), "161923")


def finish(scene, path, size, samples, draft):
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.resolution_percentage = 40 if draft else 100
    scene.cycles.samples = 8 if draft else samples
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    kit.motor.remove_stamps(path)


def desk(out, draft, name='desk', width=860, height=600):
    """The menu's desk from above, with one clean sheet of paper on the blotter for the settings."""
    scene = kit.rig()
    scene.world.color = (.1, .132, .2)
    scene.cycles.max_bounces = 5
    scene.view_settings.exposure = -.45
    kit.camera((0, -3.5, 12), (0, 0, 0), 50)
    scene.camera.data.type = 'ORTHO'
    scene.camera.data.ortho_scale = width/100
    t.prepare()
    area((-3.7, 1.3, 4.5), (0, 0, 0), 150, (1, .8, .56), 2.8)
    area((3.6, -1.1, 3.6), (0, 0, 0), 135, (.64, .8, 1), 2.15)
    area((.5, 4.7, 2), (0, 0, 0), 130, (1, .59, .29), 2)
    sun = bpy.data.lights.new('Sun', 'SUN')
    sun.energy, sun.color, sun.angle = 9, (1, .74, .43), .05
    ob = bpy.data.objects.new('Sun', sun)
    bpy.context.collection.objects.link(ob)
    ob.rotation_euler = Vector((.41, -.52, -1)).to_track_quat('-Z', 'Y').to_euler()
    # The blinds shade the wood and the props. A gap over the sheet keeps the text ground even.
    for i in range(-6, 9):
        slat = B(None, -95, -150+98*i, 285, 1900, 48, 3, '442d22', 0, -.19)
        slat.visible_camera = slat.visible_glossy = False
    # One unit is one of the window's logical pixels.
    p = G(None, -width/2, -height/2)
    extra, drop = width-860, height-600
    B(p, width/2, height/2, -11, width+400, height+400, 22, t.walnut, 0, -.08)
    B(p, 500+extra/2, 330+drop/2, 1.5, 700+extra, 560+drop, 3, M('24312c', .52, 0, 0, 117), 1.4)
    P(p, [(168, 66, 3.28), (832+extra, 66, 3.28), (832+extra, 594+drop, 3.28), (168, 594+drop, 3.28)], 1.25, t.gold, True)
    top = G(p, z=3.2)
    under = M('b89a63', .8, grit=84)
    B(top, 506+extra/2, 352+drop/2, 1, 598+extra, 432+drop, 2, under, 1, .012)
    B(top, 503+extra/2, 350+drop/2, 2.8, 592+extra, 424+drop, .8, M('d9c99c', .8), .3, -.006)
    # The sheet carries most of its own light, so the blinds leave only a faint trace behind the text.
    sheet = M('efe5c9', .9)
    shader = sheet.node_tree.nodes['Principled BSDF']
    shader.inputs['Base Color'].default_value = (.10, .092, .075, 1)
    shader.inputs['Emission Color'].default_value = (1, .80, .47, 1)
    shader.inputs['Emission Strength'].default_value = 1.45
    B(top, 503+extra/2, 349+drop/2, 4, 590+extra, 422+drop, .8, sheet, .3)
    t.lamp(top, 96, 62)
    t.telephone(top, 88, 224, .16, loop=True)
    notes_at = G(top, 98, 356+drop*.3)
    notes(notes_at)
    play(top, 60, 470+drop*.7, -.3)
    glass = G(top, 142, 548+drop)
    rocks(glass)
    pen(G(top, 836+extra, 470+drop, 0, .1))
    finish(scene, out / f'{name}.png', (2*width, 2*height), 40, draft)


def fedora(p, x, y, angle, felt, band, tall=(15, 37)):
    """A snap-brim felt hat. The front points along +x; `tall` is the ribbon's lower and upper edge."""
    g = G(p, x, y, 0, angle)
    n = 96

    def crown(a, r, z):
        soft = min(1, max(0, (z-26)/44))
        soft = soft*soft*(3-2*soft)
        front = max(0, cos(a))
        side = abs(sin(a))
        # Two thumb pinches at the front, then a crease along the top.
        pinch = 1 - .34*soft*(front*side*2)**1.5*(.35+.65*(z < 90))
        u, v = r*cos(a)*(1+.03*soft), r*sin(a)*.86*pinch
        crease = 19*soft*2.718**(-(v/13)**2)*(1 if r < 60 else .4)
        return u, v, z + soft*(5*cos(a)) - crease

    rows = [(68, 10), (68, 18), (67, 28), (66, 40), (63.5, 54), (59, 68), (52, 79), (43, 86), (32, 88), (20, 87), (9, 86), (0, 86)]
    verts = []
    for r, z in ((122, -1), (122, 2), (105, 2), (88, 2.5), (76, 5)):
        for i in range(n):
            a = i*tau/n
            k = max(0, (r-70)/52)
            lift = k*k*(17*sin(a)**2 - 13*max(0, cos(a))**2 + 9*max(0, -cos(a))**2)
            verts.append((r*cos(a), r*sin(a)*.86, z+lift))
    for r, z in rows:
        verts += [crown(i*tau/n, r, z) for i in range(n)]
    count = len(verts)//n
    faces = [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(count-1) for i in range(n)]
    shell = t.mesh(g, verts, faces, M(felt, .92, grit=60))
    low, high = tall
    ribbon = []
    for r, z in ((1.5, low), (3, low+2), (2.8, (low+high)/2), (2.6, high-2), (.5, high)):
        base = 68 if z < 18 else 68-(z-18)*.09
        ribbon += [crown(i*tau/n, base+r, z) for i in range(n)]
    faces = [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(4) for i in range(n)]
    silk = t.mesh(g, ribbon, faces, M(band, .42))
    for ob in (shell, silk):
        for face in ob.data.polygons:
            face.use_smooth = True
        smooth = ob.modifiers.new('Felt', 'SUBSURF')
        smooth.levels = smooth.render_levels = 1
    # A flat bow on the left side.
    middle = (low+high)/2
    B(g, 0, 62, middle, 30, 5, high-low-3, M(band, .42), 2)
    B(g, 0, 65, middle, 8, 4, high-low-1, M(band, .42), 1.5)
    return g


def desk_mods(out, draft):
    desk(out, draft, 'desk-mods', 1000, 800)


SCENES = {'desk': desk, 'desk-mods': desk_mods}
if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--')+1:]
    draft = '--draft' in args
    folder, *names = [a for a in args if a != '--draft']
    folder = Path(folder).resolve()
    folder.mkdir(parents=True, exist_ok=True)
    for name in names or SCENES:
        SCENES[name](folder, draft)
