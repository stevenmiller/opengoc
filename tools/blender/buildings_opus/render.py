# SPDX-License-Identifier: GPL-3.0-or-later
"""Render the second set of street buildings for make_art_pack.py --opus-buildings.

    blender -b --factory-startup -t 4 --python-exit-code 1 -P tools/blender/buildings_opus/render.py -- <out>

Same frames, camera, lamps and cell layout as buildings/render.py; none of its models. Optional
names (`opus-shop-3`) or `--columns 3 11` limit the run while working on a design.
"""
import argparse
from math import sin
from pathlib import Path
import sys

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from buildings import layout
from buildings.render import RISE, SCALE
from buildings_opus import kit, looks, roofs, walls
from vehicles import render as studio


def lettering(cache):
    """Return a function that fits painted capitals into a box on a wall."""
    def outline(word):
        if word not in cache:
            curve = bpy.data.curves.new('Sign', 'FONT')  # Blender's own built-in face
            curve.body = word
            curve.resolution_u = 3
            curve.offset = .018
            obj = bpy.data.objects.new('Sign', curve)
            bpy.context.collection.objects.link(obj)
            bpy.context.view_layer.update()
            mesh = obj.to_mesh()
            cache[word] = ([tuple(v.co[:2]) for v in mesh.vertices], [tuple(p.vertices) for p in mesh.polygons])
            obj.to_mesh_clear()
            bpy.data.objects.remove(obj, do_unlink=True)
            bpy.data.curves.remove(curve)
        return cache[word]

    def put(wall, word, x, z, wide, high, d, ink):
        points, faces = outline(word)
        left, right = min(p[0] for p in points), max(p[0] for p in points)
        # Measure the capitals, not a tail that hangs below the line.
        low, top = 0, max(p[1] for p in outline('H')[0])
        sx, sz = wide/(right-left), high/(top-low)
        # Condense a long name, but do not stretch a short one.
        sx = min(sx, sz*1.05)
        x += (wide-(right-left)*sx)/2
        for face in faces:
            wall.quad(ink, [(x+(points[i][0]-left)*sx, d, z+(points[i][1]-low)*sz) for i in face])
    return put


def row(ground, upper):
    def build(k):
        ground(k)
        k.floor(upper, 2)
        k.floor(roofs.gable, 4)
    return build


def annex(k, floors=1):
    walls.bank(k)
    k.floor(walls.office, 2)
    for i in range(floors):
        k.floor(walls.loft, 4+i)
    k.floor(roofs.flat, 4+floors, looks.plan('flat-b', k.column))


def hall(k):
    walls.hall_walls(k)
    roofs.hall_roof(k)


BUILDERS = {
    **{name: getattr(walls, name) for name in ('shop', 'walkup', 'storey', 'attic', 'flats', 'balcony', 'loft', 'cafe',
                                              'depot', 'mill', 'bank', 'office')},
    'rowhouse': row(walls.flats, walls.house), 'terrace': row(walls.cafe, walls.house),
    'works': row(walls.depot, walls.mill), 'hall': hall,
    **{name: lambda k, name=name: (roofs.hip if name[:3] == 'hip' else roofs.flat)(k, looks.plan(name, k.column))
       for name in looks.CAPS},
    'lantern': walls.workshop,
    'annex': annex, 'mezzanine': lambda k: annex(k, 2),
    'penthouse': roofs.sawtooth,
    # The stacks stand on the far row of the lot in each of the two views.
    'tower': lambda k: roofs.sawtooth(k, ((19, 82), (48, 82), (77, 82))),
    'west': lambda k: roofs.sawtooth(k, ((12, 22), (42, 22), (72, 22))),
}


def main(output, names, columns, samples):
    output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Sky')
    studio.rig(scene)
    scene.view_settings.exposure -= .35
    scene.cycles.samples = samples
    # Distant lamps light a floor alike at every height, so stacked floors meet without a step.
    for light in [o for o in scene.objects if o.type == 'LIGHT']:
        light.location *= 15
        light.data.energy *= 15**2
        light.data.size *= 15
    paints, signs = {}, lettering({})
    jobs = [job for job in looks.renders()
            if (not names or job[0] in names or job[1] in names) and (not columns or job[2] in columns)]
    if not jobs:
        raise ValueError('no such module or column')
    for name, part, column in jobs:
        module = looks.modules(part)[0]
        mesh = kit.Mesh()
        BUILDERS[part](walls.Site(mesh, looks.look(column, part), column, signs))
        obj = mesh.finish(name, paints)
        height = layout.height(module)
        scene.camera.location.z = 12*sin(studio.layout.PITCH) + (height-layout.HEIGHT)/2/RISE
        scene.camera.data.ortho_scale = max(layout.WIDTH, height)/SCALE
        scene.render.resolution_x = layout.WIDTH*layout.SAMPLES
        scene.render.resolution_y = height*layout.SAMPLES
        path = output/f'{name}.png'
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        studio.remove_stamps(path)
        data = obj.data
        bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.meshes.remove(data)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('output', type=Path, help='PNG folder outside the repository')
    parser.add_argument('names', nargs='*', help='optional modules or render names')
    parser.add_argument('--columns', type=int, nargs='+', help='only these of the 48 wall choices')
    parser.add_argument('--samples', type=int, default=20)
    args = parser.parse_intermixed_args(sys.argv[sys.argv.index('--')+1:])
    main(args.output.resolve(), args.names, args.columns, args.samples)
