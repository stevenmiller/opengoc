# SPDX-License-Identifier: GPL-3.0-or-later
"""Studio views of the street models for the book's three vehicle rows."""
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import render as motor


# The advertisement's own finish. Coaches of the street keep theirs: only these photographs use it.
FINISH = {
    'sedan': {'Smoked glass': (.40, .35, .27), 'Galvanized steel': (.085, .085, .070), 'Tyre': (.060, .058, .044)},
    'van': {'Smoked glass': (.30, .29, .27), 'Porcelain': (.22, .092, .016), 'Lacquer': (.13, .055, .012), 'Galvanized steel': (.070, .068, .080), 'Tyre': (.045, .044, .042)},
    'coupe': {'Smoked glass': (.16, .16, .14), 'Galvanized steel': (.17, .17, .17), 'Tyre': (.040, .038, .036)},
}
# Where the lens stands. The saloon is taken twice: from the side for the narrow list row, and
# from the front corner for the sale; the other two fill both places from one picture.
VIEWS = {'saloon': (1.5, -13, 1.9), 'sedan': (9.2, -7.8, 2.3), 'van': (7.0, -9.4, 3.1), 'coupe': (8.6, -7.8, 3.7)}


def box(thing):
    return list(zip(*(thing.matrix_world @ Vector(corner) for corner in thing.bound_box)))


def oak_wheels():
    """Red-brown spokes and rims inside the four tyres."""
    wood = motor.paint('Spokes', (.23, .062, .026), 0, .5)
    bpy.context.view_layer.update()
    for thing in bpy.context.scene.objects:
        if thing.type in ('MESH', 'CURVE'):
            x, y, z = box(thing)
            if min(map(abs, y)) > .75 and max(z) < .70 and min(z) > .12 and max(abs(abs(v)-1.51) for v in x) < .29:
                thing.data.materials[0] = wood


def town_car():
    """A longer bonnet and a lower, shorter cabin. The wheels and the lamps move whole."""
    def along(x):
        return x - .30*(min(max(x, -1.05), .66)+1.05)/1.71+ .72*(min(max(x, .70), 1.08)-.70)/.38

    def place(v):
        return Vector((along(v.x), v.y, v.z if v.z < 1.21 else 1.21+(v.z-1.21)*.86))
    bpy.context.view_layer.update()
    for thing in bpy.context.scene.objects:
        if thing.type not in ('MESH', 'CURVE'):
            continue
        to, back = thing.matrix_world.copy(), thing.matrix_world.inverted()
        x, _, z = box(thing)
        left, right = min(x), max(x)
        if right-left < .35 and max(z) < 1.21:
            # Louvres, lamps and hubs keep their shape and only change place.
            middle = (left+right)/2
            thing.matrix_world = Matrix.Translation((along(middle)-middle, 0, 0)) @ to
            continue
        if thing.type == 'MESH':
            for v in thing.data.vertices:
                v.co = back @ place(to @ v.co)
            continue
        for line in thing.data.splines:
            for point in line.bezier_points:
                for handle in ('handle_left', 'co', 'handle_right'):
                    setattr(point, handle, back @ place(to @ getattr(point, handle)))
            for point in line.points:
                point.co = (*(back @ place(to @ point.co.to_3d())), point.co.w)


def floor(model, colour):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Cyclorama')
    motor.rig(scene)
    motor.motor_paints()
    motor.chassis = bpy.data.objects.new(model, None)
    scene.collection.objects.link(motor.chassis)
    motor.build(model, motor.paint('Coachwork', colour, .25, .31))
    scene.render.resolution_x, scene.render.resolution_y = 640, 420
    return scene


def light(place, target, energy, size, colour=(1, 1, 1)):
    bpy.ops.object.light_add(type='AREA', location=place)
    lamp = bpy.context.object
    lamp.data.energy, lamp.data.size, lamp.data.color = energy, size, colour
    lamp.rotation_euler = (target - lamp.location).to_track_quat('-Z', 'Y').to_euler()


def aim(camera, place, target):
    camera.location = Vector(place)
    camera.rotation_euler = (target - camera.location).to_track_quat('-Z', 'Y').to_euler()


def stage(name, colour):
    """One of the vehicles for sale, as the advertisement shows it."""
    model = 'sedan' if name == 'saloon' else name
    scene = floor(model, colour)
    for enamel, tint in FINISH[model].items():
        bpy.data.materials[enamel].node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value = (*tint, 1)
    if model == 'sedan':
        oak_wheels()
        town_car()
    target = Vector(({'van': -.25, 'sedan': .21}.get(model, 0), 0, .86))
    aim(scene.camera, VIEWS[name], target)
    # A lens close enough for the near wheel and the radiator to grow, as in a dealer's photograph.
    scene.camera.data.type, scene.camera.data.angle = 'PERSP', .56
    # A warm lamp low in front parts the dark wings from the tyres and leaves the roof alone.
    light((5, -6, 1.1), target, 120, 3, (1, .90, .74))
    return scene


def badge(colour):
    """The upright radiator between the two headlamps, for the tiny keys."""
    scene = floor('sedan', colour)
    target = Vector((0, 0, .95))
    aim(scene.camera, (10, -7, 2), target)
    scene.camera.data.ortho_scale = 6.4
    light((2, 4, 5), target, 650, 4)
    return scene


def photograph(output, name, scene):
    path = output / f'showroom-{name}.png'
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    motor.remove_stamps(path)


if __name__ == '__main__':
    out = Path(sys.argv[sys.argv.index('--')+1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    for name in ('saloon', 'sedan'):
        photograph(out, name, stage(name, (.10, .105, .08)))
    # The truck of the lists is a closed panel van.
    photograph(out, 'delivery', stage('van', (.36, .16, .035)))
    photograph(out, 'coupe', stage('coupe', motor.PAINTS['coupe']))
    photograph(out, 'badge', badge((.66, .46, .21)))
