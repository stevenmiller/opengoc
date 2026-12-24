# SPDX-License-Identifier: GPL-3.0-or-later
"""Studio views of the street models for the book's three vehicle rows."""
import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import render as motor


def stage(model, colour, view):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Cyclorama')
    motor.rig(scene)
    motor.motor_paints()
    motor.chassis = bpy.data.objects.new(model, None)
    scene.collection.objects.link(motor.chassis)
    motor.build(model, motor.paint('Coachwork', colour, .25, .31))
    camera = scene.camera
    camera.location = Vector(view)
    target = Vector((-.25 if model == 'van' else 0, 0, .95))
    camera.rotation_euler = (target - camera.location).to_track_quat('-Z', 'Y').to_euler()
    camera.data.ortho_scale = 6.4
    # A rim light separates the dark wings from the tyres at list size.
    bpy.ops.object.light_add(type='AREA', location=(2, 4, 5))
    rim = bpy.context.object
    rim.data.energy, rim.data.size = 650, 4
    rim.rotation_euler = (target - rim.location).to_track_quat('-Z', 'Y').to_euler()
    scene.render.resolution_x, scene.render.resolution_y = 640, 420
    return scene


def photograph(output, model, colour, view, name=None):
    scene = stage(model, colour, view)
    path = output / f'showroom-{name or model}.png'
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    motor.remove_stamps(path)


if __name__ == '__main__':
    out = Path(sys.argv[sys.argv.index('--')+1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    photograph(out, 'sedan', (.10, .105, .08), (4.4, -10, 2.2))
    # The truck of the lists is a closed panel van.
    photograph(out, 'van', (.36, .16, .035), (6.2, -10, 3.4), 'delivery')
    photograph(out, 'coupe', motor.PAINTS['coupe'], (9, -8, 4))
    # Show the upright radiator between the two headlamps on the tiny keys.
    photograph(out, 'sedan', (.66, .46, .21), (10, -7, 2), 'badge')
