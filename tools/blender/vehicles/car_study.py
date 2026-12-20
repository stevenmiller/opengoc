# SPDX-License-Identifier: GPL-3.0-or-later
"""Compare three body styles without writing into the vehicle kit.

blender -b --factory-startup -t 2 --python-exit-code 1 -P tools/blender/vehicles/car_study.py -- OUT --design A
Repeat with current and B. The optional trailing paint names use render.PAINTS.
"""
import argparse
from pathlib import Path
import sys

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import render as motor
from render import layout


def photograph(directory, design, name):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Sky')
    motor.rig(scene)
    motor.motor_paints()
    motor.chassis = bpy.data.objects.new(name, None)
    scene.collection.objects.link(motor.chassis)
    body = motor.paint(name, motor.PAINTS[name], .18, .26)
    if design == 'current':
        motor.build_classic(motor.style_of(name), body)
    else:
        import coachwork
        coachwork.build(motor, name, body, design)

    for heading in (8, 6, 4, 10, 7):
        path = directory / layout.filename(name, heading)
        if heading == 7:
            # Same projection and illumination. Only increase the sample grid.
            scene.render.resolution_percentage = 400
            path = directory / f'{name}-hero.png'
        motor.chassis.rotation_euler.z = layout.yaw(heading)
        scene.render.filepath = str(path)
        bpy.ops.render.render(write_still=True)
        motor.remove_stamps(path)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('output', type=Path)
    parser.add_argument('--design', choices=('current', 'A', 'B'), required=True)
    parser.add_argument('paints', nargs='*', default=['sedan', 'coupe2', 'van'])
    args = parser.parse_intermixed_args(sys.argv[sys.argv.index('--') + 1:])
    destination = args.output.resolve() / args.design
    destination.mkdir(parents=True, exist_ok=True)
    for paint in args.paints:
        if motor.style_of(paint) not in motor.COACHWORK:
            parser.error(f'not a study vehicle: {paint}')
        photograph(destination, args.design, paint)
