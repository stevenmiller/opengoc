# SPDX-License-Identifier: GPL-3.0-or-later
"""Shared deterministic scene setup for the independently modelled pilot."""
import math
import os
import sys

import bpy
from mathutils import Vector


def start(size=32):
    bpy.ops.object.select_all(action='SELECT')
    bpy.ops.object.delete(use_global=False)
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = 16
    scene.cycles.use_denoising = False
    scene.cycles.seed = 0
    scene.render.threads_mode = 'FIXED'
    scene.render.threads = 1
    scene.render.resolution_x = size
    scene.render.resolution_y = size
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGBA'
    scene.render.film_transparent = True
    scene.view_settings.view_transform = 'Stand' + 'ard'
    scene.world.color = (0.28, 0.28, 0.28)
    bpy.ops.object.camera_add(location=(5, -5, 4.3824829))
    camera = bpy.context.object
    camera.rotation_euler = (Vector((0, 0, 0.3)) - camera.location).to_track_quat('-Z', 'Y').to_euler()
    camera.data.type = 'ORTHO'
    camera.data.ortho_scale = 4.1
    scene.camera = camera
    bpy.ops.object.light_add(type='AREA', location=(-3, -4, 7))
    bpy.context.object.data.energy = 500
    bpy.context.object.data.shape = 'DISK'
    bpy.context.object.data.size = 5
    return scene


def material(name, colour):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*colour, 1)
    mat.use_nodes = True
    mat.node_tree.nodes.get('Principled BSDF').inputs['Base Color'].default_value = (*colour, 1)
    mat.node_tree.nodes.get('Principled BSDF').inputs['Roughness'].default_value = 1
    return mat


def box(name, loc, scale, mat):
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc)
    obj = bpy.context.object
    obj.name = name
    obj.dimensions = scale
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    obj.data.materials.append(mat)
    return obj


def render(name):
    output = sys.argv[sys.argv.index('--') + 1]
    os.makedirs(output, exist_ok=True)
    path = os.path.join(output, name + '.png')
    bpy.context.scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    # Blender writes timestamps and render durations as PNG metadata. Remove
    # only text/EXIF chunks, retaining colour profile and compressed pixels.
    import struct
    with open(path, 'rb') as source:
        data = source.read()
    result = bytearray(data[:8])
    pos = 8
    while pos < len(data):
        length = struct.unpack_from('>I', data, pos)[0]
        end = pos + length + 12
        if data[pos + 4:pos + 8] not in (b'tEXt', b'zTXt', b'iTXt', b'eXIf'):
            result.extend(data[pos:end])
        pos = end
    with open(path, 'wb') as dest:
        dest.write(result)
