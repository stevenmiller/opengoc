# SPDX-License-Identifier: GPL-3.0-or-later
"""Fixed camera and lights for horizontal strips of independently lit models."""
from math import pi


def init():
    import bpy
    from mathutils import Vector

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.device = 'CPU'
    scene.cycles.samples = 14
    scene.cycles.use_denoising = False
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.max_bounces = 0
    scene.cycles.seed = 17
    scene.view_settings.view_transform = 'Stand' + 'ard'  # Blender enum, as in common.py
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGBA'
    scene.render.resolution_percentage = 100
    scene.render.dither_intensity = 0
    bpy.ops.object.camera_add(location=(0, -220, 40), rotation=(pi / 2, 0, 0))
    scene.camera = bpy.context.object
    scene.camera.data.type = 'ORTHO'
    scene.camera.data.clip_end = 500
    # Broad frontal fill keeps small eyelids readable under the key light.
    for direction, power, softness, colour in [((-5, -8, 6), 2.45, .46, (1, .96, .91)),
                                              ((4, -9, 1), 1.45, .62, (.9, .94, 1)),
                                              ((0, -5, -4), .48, .7, (1, .87, .8)),
                                              ((2, 1, 3), 2, .42, (1, .95, .87))]:
        bpy.ops.object.light_add(type='SUN')
        lamp = bpy.context.object
        lamp.rotation_euler = Vector(direction).to_track_quat('Z', 'Y').to_euler()
        lamp.data.energy, lamp.data.angle, lamp.data.color = power, softness, colour
    return scene


def shoot(scene, models, path):
    import bpy
    count = len(models)
    scene.camera.data.ortho_scale = count * 80
    scene.render.resolution_x, scene.render.resolution_y = count * 240, 240
    scene.render.filepath = str(path.resolve())
    objects = [m.place((i - (count-1)/2) * 80) for i, m in enumerate(models)]
    bpy.ops.render.render(write_still=True)
    for obj in objects:
        mesh = obj.data
        bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.meshes.remove(mesh)
