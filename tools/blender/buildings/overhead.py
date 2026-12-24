# SPDX-License-Identifier: GPL-3.0-or-later
"""Straight-down pictures for the rooftop view (20 px roofs), the city plan (32 px blocks) and their markers.

This script renders the whole overhead kit. The map tiles are modelled in citymap.py and the markers in
vehicles/map_marks.py, both on the printed pixel grid of mapkit.py. The 96-unit blocks below, in the
paints of the street modules, are the page of a bound map (portraits/miniatures.py) and the ground of
the optional joined landmarks. Only the PNGs feed the pack, see overhead_convert.py.
"""
import argparse
from math import radians, sqrt
from pathlib import Path
from random import Random
import sys

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from buildings import citymap, overhead_layout as layout, render as street, surfaces, weather
from vehicles import map_marks, render as studio

K = 38                      # pixels per Blender unit, as in the street modules
XY = sqrt(2) / K            # one model unit along a wall, in Blender units
PLAN_SIZE = layout.PLAN_SIZE
G = -19                     # top of the road surface in model units
# Seen from far above, these blocks are exposed brighter than the street modules and their road paint is lifted.
# They now serve the bound map of miniatures.py and the optional landmarks; citymap.py has its own light.
EXPOSURE = 0.19             # absolute exposure in stops, independent of the street studio
ROAD_LIGHT = 1.85           # road paint brightness relative to the street module paint
# Compensate for the warm key on the large roof planes, not on the streets.
# Tile is grey here, clay is the occasional russet accent. Lead keeps a blue cast.
ROOF_PAINT = {
    'slate': (0.29, 0.31, 0.32), 'zinc': (0.39, 0.42, 0.44),
    'tile': (0.32, 0.34, 0.35), 'lead': (0.22, 0.26, 0.30),
    'clay': (0.43, 0.25, 0.19), 'concrete': (0.49, 0.49, 0.46),
}
PAINT_LIGHT = {'grass': 0.60, 'moss': 0.60, 'leaf': 0.60}
WATER_LIGHT = 1.80           # canal and basin water
PLAN_PAVING = 0.6           # the paving of a plan block is dimmer than a rooftop pavement: blocks are mostly roofs and gaps


class Top(street.Module):
    """A module seen from above: u to the right, v up the picture, z towards the sun."""
    def __init__(self, dx=0, dy=0):
        super().__init__()
        self.dx, self.dy = dx, dy
        self.turns = 0

    def box(self, ink, u, v, z, w, d, h, slope=0):
        if u > 110 or v > 110 or u + w < -14 or v + d < -14:
            return
        i = len(self.vertices)
        for top in (0, h):
            for a, b in ((0, 0), (1, 0), (1, 1), (0, 1)):
                x, y = u + a * w - 48, v + b * d - 48
                for _ in range(self.turns):
                    x, y = -y, x
                self.vertices.append(((x + self.dx) * XY, (y + self.dy) * XY,
                                      (self.lift + z + top + b * slope) / street.RISE))
        for quad in ((3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4),
                     (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)):
            self.faces.append(tuple(i + j for j in quad))
            self.inks.append(ink)


# ---------------------------------------------------------------- helpers

def underlay(m, ink='asphalt'):
    m.box(ink, -16, -16, -24, 128, 128, 5)


def flecks(m, ink_a, ink_b, z, rng, count=260, size=1.4):
    for _ in range(count):
        m.box(rng.choice((ink_a, ink_b)), rng.uniform(-4, 98), rng.uniform(-4, 98), z,
              rng.uniform(0.5, size), 0.8, 0.05)


def asphalt(m, seed=3):
    underlay(m)
    flecks(m, 'grit', 'tar', G, Random(seed), 95)


def slabs(m, u0, v0, u1, v1, tone=''):
    """Paving flags; `tone` 'plan_' picks the dimmer paints of the plan blocks."""
    m.box(tone + 'joint', u0, v0, G, u1 - u0, v1 - v0, 2.55)
    step = 12 if tone else 24
    for x in range(int(u0), int(u1), step):
        for y in range(int(v0), int(v1), step):
            pale = (x // step + 2 * (y // step)) % 4 == 0
            m.box(tone + ('chalk' if pale else 'paver'), x, y, G, step - 0.7, step - 0.7, 3)


# ---------------------------------------------------------------- plan blocks (one block is one 96-unit picture)

def ring(m, seed, w=8):
    asphalt(m, seed)
    slabs(m, 0, 0, 96, 96, 'plan_')


def roof_slab(m, x, y, w, d, ink, top, rim=True):
    m.box(ink, x, y, top, w, d, 1.2)
    if rim:
        for k, (bx, by, bw, bd) in enumerate(((x, y, w, 2), (x, y + d - 2, w, 2), (x, y, 2, d), (x + w - 2, y, 2, d))):
            # At plan scale a two-unit coping colours much of the roof.
            m.box('concrete', bx, by, top, bw, bd, 2.2 + 0.05 * k)


def gable_strips(m, ink, x, y, w, d, top, axis, rise=5, steps=6):
    """A pitched roof as stepped slabs rising to a ridge along `axis` ('x' or 'y')."""
    n = steps
    for k in range(n):
        for half in (0, 1):
            f = (k + 1) / n
            if axis == 'x':
                span = d / 2 / n
                yy = y + k * span if half == 0 else y + d - (k + 1) * span
                m.box(ink, x, yy, top, w, span + 0.1, 0.6 + rise * f)
            else:
                span = w / 2 / n
                xx = x + k * span if half == 0 else x + w - (k + 1) * span
                m.box(ink, xx, y, top, span + 0.1, d, 0.6 + rise * f)
    cap = 'clay' if ink == 'clay' else 'zinc'
    if axis == 'x':
        m.box(cap, x, y + d / 2 - 1, top + rise, w, 2, 1.2)
    else:
        m.box(cap, x + w / 2 - 1, y, top + rise, 2, d, 1.2)


def sawtooth(m, x, y, w, d, top, axis='y', bays=5):
    """Factory roof: slate ribs with a glazed face to each, running along `axis`."""
    m.box('slate', x, y, top, w, d, 1)
    for i in range(bays):
        if axis == 'y':
            bx = x + i * w / bays
            m.box('zinc', bx, y, top + 1, w / bays * 0.55, d, 2.4)
            m.box('sky', bx + w / bays * 0.55, y, top + 1, w / bays * 0.3, d, 1.4)
        else:
            by = y + i * d / bays
            m.box('zinc', x, by, top + 1, w, d / bays * 0.55, 2.4)
            m.box('sky', x, by + d / bays * 0.55, top + 1, w, d / bays * 0.3, 1.4)


def building(m, x, y, w, d, style, rng, height=7):
    top = G + height
    m.box('mortar', x, y, G, w, d, height)
    if style == 'tar':
        roof_slab(m, x, y, w, d, rng.choice(('slate', 'slate', 'lead')), top)
        sw, sd = max(5.0, w * 0.3), max(5.0, d * 0.26)
        sx, sy = x + w * rng.uniform(0.2, 0.5), y + d * rng.uniform(0.2, 0.55)
        m.box('iron', sx, sy, top + 1.2, sw, sd, 1.6)
        m.box('sky', sx + 0.8, sy + 0.8, top + 2.8, sw - 1.6, sd - 1.6, 0.8)
        if rng.random() < 0.65:
            m.box('clay', x + w * 0.66, y + d * 0.62, top + 1.2, 5, 5, 5)
    elif style == 'stone':
        roof_slab(m, x, y, w, d, rng.choice(('concrete', 'zinc', 'slate')), top)
        m.box('iron', x+w*.2, y+d*.31, top+1.2, w*.5, d*.26, 1.5)
        m.box('zinc', x+w*.24, y+d*.34, top+2.7, w*.42, d*.2, .7)
    elif style == 'pitch':
        # Only one corner of a court is eligible for the warm accent.
        accent = 'clay' if (x, y) == (12, 12) else 'slate'
        gable_strips(m, rng.choice(('tile', accent, 'lead', 'zinc')), x, y, w, d, top, rng.choice('xy'))
    elif style == 'lantern':
        roof_slab(m, x, y, w, d, 'iron', top, False)
        for i in range(max(2, int(w // 6))):
            m.box('sky', x + 1.5 + i * 6, y + 2, top + 1.2, 3.4, d - 4, 1)
            m.box('zinc', x + 5 + i * 6, y + 2, top + 1.2, 1.2, d - 4, 1.4)
    else:  # a flat roof of light asphalt with a stack
        roof_slab(m, x, y, w, d, 'lead', top)
        m.box('clay', x + w * 0.3, y + d * 0.3, top + 1.2, 5, 5, 6)


def city_block(m, seed, tone):
    rng = Random(seed)
    ring(m, seed)
    # One common plinth, with the pavement and its shadow outside the
    # replaceable court. Vary the roof finish, never the plot boundaries.
    m.box('iron', 10, 10, G, 76, 76, 4)
    m.box('paver', 36, 36, G + 4, 24, 24, 0.5)
    unit = 96 / PLAN_SIZE
    side = 7.5 * unit  # leave half a pixel for the seam between eight-pixel plots
    for x, y in layout.court_plots():
        building(m, x * unit, y * unit, side, side, rng.choice(tone), rng, height=rng.choice((7, 9, 12)))


def plan_piece(m, n):
    """The blocks of the bound map in portraits/miniatures.py. The game's own plan is in citymap.py."""
    if n == 8:   # works with a round tank on a sawtooth roof
        asphalt(m, 8)
        slabs(m, 0, 0, 96, 96, 'plan_')
        sawtooth(m, 8, 8, 80, 80, G + 6, 'y', 9)
        surfaces.disc(m, 'zinc', 66, 66, 22, G + 7, 3)
        surfaces.disc(m, 'sky', 66, 66, 18, G + 10, 1)
        return
    tones = {1: ('tar', 'tar', 'lantern', 'pitch'), 2: ('pitch', 'pitch', 'tar', 'flat'),
             3: ('tar', 'pitch', 'flat', 'tar'), 15: ('flat', 'tar', 'flat', 'pitch'),
             16: ('flat', 'pitch', 'tar', 'flat'), 17: ('pitch', 'flat', 'flat', 'tar'),
             18: ('tar', 'flat', 'pitch', 'flat')}[n]
    city_block(m, n, tones)


# ---------------------------------------------------------------- the renderer

def build_scene():
    from mathutils import Vector
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Sky')
    studio.rig(scene)
    scene.cycles.samples = 10
    for light in [o for o in scene.objects if o.type == 'LIGHT']:
        bpy.data.objects.remove(light, do_unlink=True)
    # A fixed key from the upper left and a cool fill from the right. Sunlight, so that every piece
    # of the map is lit the same way wherever it sits.
    for direction, power, tint in (((0.55, -0.45, -0.70), 2.4, (1, 0.88, 0.72)),
                                   ((-0.6, 0.25, -0.75), 0.5, (0.74, 0.87, 1))):
        bpy.ops.object.light_add(type='SUN')
        obj = bpy.context.object
        obj.data.energy, obj.data.color, obj.data.angle = power, tint, radians(4)
        obj.rotation_euler = Vector(direction).to_track_quat('-Z', 'Y').to_euler()
    scene.camera.data.type = 'ORTHO'
    scene.camera.rotation_euler = (0, 0, 0)
    return scene


def paints_for():
    paints = {name: studio.paint(name, tuple(c * PAINT_LIGHT.get(name, 1) for c in color), roughness=0.65)
              for name, color in street.COLOURS.items() if name not in ROOF_PAINT and name != 'asphalt'}
    weather.ROOF = weather.ROOF | {'concrete'}
    for name, colour in ROOF_PAINT.items():
        paints[name] = studio.paint(name, colour, roughness=0.7)
        if name in ('slate', 'tile', 'clay', 'lead'):
            shade = 'shade_' + name
            paints[shade] = studio.paint(shade, tuple(c * 0.47 for c in colour), roughness=0.7)
    # The road is lighter than in the street view: a whole map of it must still read at 20 pixels.
    paints['asphalt'] = studio.paint('asphalt', tuple(c * ROAD_LIGHT for c in street.COLOURS['asphalt']), roughness=0.65)
    weather.GROUND = weather.GROUND | {'plan_paver', 'plan_chalk'}     # worn like the rooftop paving
    for name in ('joint', 'paver', 'chalk'):
        paints['plan_' + name] = studio.paint('plan_' + name, tuple(c * PLAN_PAVING for c in street.COLOURS[name]), roughness=0.65)
    paints['water'] = studio.paint('water', tuple(c * WATER_LIGHT for c in (0.022, 0.069, 0.125)), roughness=0.3)
    paints['ripple'] = studio.paint('ripple', tuple(c * WATER_LIGHT for c in (0.084, 0.18, 0.27)), roughness=0.3)
    for paint in paints.values():
        weather.weather(paint, distant=True)
    return paints


def main(output, selected):
    output.mkdir(parents=True, exist_ok=True)
    citymap.render(output, selected)
    map_marks.render(output, selected)
    # The original map has no signs of its own on works and shops, so the joined landmark roofs are
    # only made when asked for by name (docs/status/art-audit.md, Overhead kit).
    joined = [key for key in layout.LANDMARKS if any(layout.landmark_name(*key).startswith(s) for s in selected)]
    motors = not selected or any('traffic-'.startswith(s) for s in selected)
    if not joined and not motors:
        return
    scene = build_scene()
    if joined:
        from buildings import landmarks
        paints = paints_for()
        for group, key in joined:
            name = layout.landmark_name(group, key)
            obj = landmarks.build(group, key).finish(name, paints)
            scene.camera.location = (0, 0, 30)
            scene.camera.data.ortho_scale = 288 * XY
            scene.render.resolution_x = scene.render.resolution_y = 3 * layout.ROOF_SIZE * layout.SAMPLES
            scene.view_settings.exposure = EXPOSURE - .34
            path = output / f'{name}.png'
            scene.render.filepath = str(path)
            bpy.ops.render.render(write_still=True)
            street.remove_stamps(path)
            mesh = obj.data
            bpy.data.objects.remove(obj, do_unlink=True)
            bpy.data.meshes.remove(mesh)
    if motors:
        from vehicles import map_traffic
        map_traffic.render(scene, output)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='PNG output folder')
    parser.add_argument('names', nargs='*', help='optional name prefixes: roof-, border-, plan-, court-, lowborder-, mark-, '
                                                 'traffic-, and landmark- (made only on request)')
    args = parser.parse_intermixed_args(sys.argv[sys.argv.index('--') + 1:])
    main(args.output.resolve(), args.names)
