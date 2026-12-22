# SPDX-License-Identifier: GPL-3.0-or-later
"""The street orders' pointer objects: revolver, bat, two trails of shoe prints and the red arrow.

Called by render.py; the kit's file names are order-21.png to order-24.png. One Blender unit
is ONE POINTER PIXEL, as in the organiser keys, whose modelling tools and lights these share.
Only the object is lit here. tools/ui_art/cursors.py cuts it to the 26 pixel frame, adds the
ink line and lays it over the open ring beside the small arrow.
"""
from pathlib import Path
import sys

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[2]/'ui_art'))
import key_models as k

FRAME, GRID = 26, 16  # pointer pixels across, and render samples across each of them
STEEL = ((0, '#2b323c'), (.36, '#5d6773'), (.60, '#9aa5b0'), (.80, '#dbe2e6'), (.94, '#ffffff'))
CREAM, YELLOW = '#fff3d6', '#ffd21c'


def seat(x, y, tilt=0., scale=1.):
    """An origin at a pixel corner of the frame, counted from its top left. Tilt is anticlockwise."""
    return k.seat((x-FRAME/2, 0, FRAME/2-y), scale, (0, -tilt, 0))


def pistol():
    """A long revolver across the ring, its muzzle a little raised."""
    root = seat(13, 14.6, -7)
    steel, dark = k.foil(*STEEL), k.ink('#5b6572', .35, .2)
    grip = k.ink('#8f4d28', .34, glow=.1)
    k.loft([(x, 0, 2.2, r, r) for x, r in ((-11.9, .95), (-11.4, 1.1), (0, 1.1))], steel, root, 'x', line=0)
    k.plate([(-.8, 3.6), (5.4, 3.6), (7.0, 2.4), (6.6, -.6), (-.8, -.9)], -.9, 1.8, dark, root, .3, line=0)
    k.loft([(x, 0, 1.4, r, r) for x, r in ((-.4, 1.6), (.1, 2.1), (4.1, 2.1), (4.6, 1.6))], steel, root, 'x', line=0)
    k.plate([(5.8, 2.6), (7.4, 4.8), (8.8, 4.4), (7.4, 1.8)], -.5, 1., steel, root, .15, line=0)  # hammer
    k.plate([(4.7, .4), (7.0, 1.8), (8.4, -.6), (10.6, -5.0), (9.4, -6.8), (6.9, -6.6), (6.0, -3.2)], -1.2, 2.4,
            grip, root, .8, segments=3, line=0)
    k.cord(k.curve([(1.2, 0, -.6), (1.7, 0, -3.0), (3.8, 0, -3.3), (5.4, 0, -1.8)], 6), .5, steel, root, line=0)


def bat():
    """Knob at the lower left, barrel at the upper right."""
    root = seat(13.7, 14.2, 44)
    wood, tape = k.ink('#a86e3e', .4), k.ink('#55301f', .7)
    rings = [(-13.1, 1.1), (-12.7, 1.7), (-12.0, 1.7), (-11.5, 1.05), (-6, 1.1), (-1, 1.55), (4, 2.35),
             (8, 2.75), (11, 2.75), (12.3, 2.3), (12.9, 1.3)]
    k.loft([(x, 0, 0, r, r) for x, r in rings], wood, root, 'x', line=0)
    k.loft([(x, 0, 0, 1.22, 1.22) for x in (-11.4, -7.2)], tape, root, 'x', line=0)


def sole(x, y, colour, side):
    """One raised print, eight pixels long: the sole leads to the left and the heel follows. Side is 1 or -1."""
    root = seat(x, y)
    paint = k.ink(colour, .5, glow=.22)
    outer = [(-4.1, -.5), (-2.8, -2.05), (-1.1, -2.05), (-.3, -1.05), (1.05, -1.05), (1.05, 1.75), (-1, 2.05), (-2.8, 2.05), (-4.1, .7)]
    heel = [(1.95, -1.05), (3.2, -1.05), (4.1, -.2), (4.1, 1.0), (3.2, 2.05), (1.95, 2.05)]
    for outline in (outer, heel):
        k.plate([(u, side*v) for u, v in outline], -.8, 1.6, paint, root, .7, segments=2, line=0)


def trail():
    """The man followed in cream, the man behind him in yellow: a right and a left shoe each."""
    for x, y, colour, side in ((9, 11, CREAM, 1), (5, 18, CREAM, -1), (21, 11, YELLOW, 1), (17, 18, YELLOW, -1)):
        sole(x, y, colour, side)


def arrow():
    """Go here: a faceted red arrow from the lower right, pointing where the small one does."""
    root = seat(9, 9, -45)
    # The barbs run level and upright on the pixel grid.
    k.plate([(0, 0), (5.7, 5.7), (5.7, 1.9), (20, 1.9), (20, -1.9), (5.7, -1.9), (5.7, -5.7)], -1.4, 2.8,
            k.ink('#e4231d', .34, glow=.12), root, .5, segments=1, line=0)
    # The key light falls along the shaft, so its bright and shaded sides are painted on.
    for colour, z0, z1 in (('#ff7a62', .5, 1.5), ('#a3121a', -1.7, -.7)):
        k.plate([(4.2, z0), (19.4, z0), (19.4, z1), (4.2, z1)], -1.5, .2, k.ink(colour, .4, glow=.2), root, 0, line=0)


SUBJECTS = {21: pistol, 22: bat, 23: trail, 24: arrow}


def render(root, number):
    k.inks.clear()
    k.studio()
    k.scene.render.resolution_x = k.scene.render.resolution_y = FRAME*GRID
    k.scene.camera.data.ortho_scale = FRAME
    SUBJECTS[number]()
    path = root/f'order-{number}.png'
    k.scene.render.filepath = str(path.resolve())
    bpy.ops.render.render(write_still=True)
    return path
