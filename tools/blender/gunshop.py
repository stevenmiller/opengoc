# SPDX-License-Identifier: GPL-3.0-or-later
"""Resources still lifes. Run in Blender 5.2 with -- <studio-directory>."""
from math import pi
from pathlib import Path
import sys
import tempfile
from zipfile import ZipFile

import bpy
from mathutils import Vector

HERE = Path(__file__).resolve().parent
SOURCES = HERE / 'third_party'
sys.path.insert(0, str(HERE))
from office.props import B, C, G, M, P, kit


def shotgun():
    # Two assemblies. Use the world model, including its child named v_bolt.
    with ZipFile(SOURCES / 'model12-trench/retro-model-12-trench.zip') as src, tempfile.TemporaryDirectory() as tmp:
        fbx = src.extract('source/sketchfab_m12.fbx', tmp)
        bpy.ops.wm.fbx_import(filepath=fbx)
        unused = bpy.data.objects['v_gun']
        for ob in [*unused.children_recursive, unused]:
            bpy.data.objects.remove(ob, do_unlink=True)
        bpy.data.objects['w_gun'].rotation_euler.z = -pi / 2
        image = bpy.data.images.load(src.extract('textures/t_m1912_world.png', tmp))
        image.pack()
        tree = bpy.data.materials['m_m12_world'].node_tree
        tex = tree.nodes.new('ShaderNodeTexImage')
        tex.image = image
        bsdf = tree.nodes.get('Principled BSDF')
        tree.links.new(tex.outputs['Color'], bsdf.inputs['Base Color'])
        bsdf.inputs['Roughness'].default_value = .42
        bsdf.inputs['Metallic'].default_value = .25


def thompson():
    folder = SOURCES / 'gangster-tommy-gun'
    bpy.ops.wm.fbx_import(filepath=str(folder / 'tommy.fbx'))
    ob = bpy.data.objects['Tommy Gun']
    ob.scale *= .002
    ob.rotation_euler.z += pi
    maps(ob, folder / 'thompson.zip', ('BaseCo', 'Roughn', 'Metall', 'Normal'))


def twins():
    folder = SOURCES / 'colt-1911'
    bpy.ops.wm.fbx_import(filepath=str(folder / 'colt.fbx'))
    ob, = (o for o in bpy.context.scene.objects if o.type == 'MESH')
    maps(ob, folder / 'maps.zip', ('BaseColor', 'Roughness', 'Metallic', 'Normal'))
    other = ob.copy()
    bpy.context.scene.collection.objects.link(other)
    for item, sign in ((ob, 1), (other, -1)):
        item.scale *= .5
        item.scale.x *= sign
        item.location.x = -1.17 * sign
        item.rotation_euler.y += -.1 * sign


def maps(ob, archive, names):
    tree = ob.data.materials[0].node_tree
    bsdf = tree.nodes.get('Principled BSDF')
    with ZipFile(archive) as src, tempfile.TemporaryDirectory() as tmp:
        for name, socket in zip(names, ('Base Color', 'Roughness', 'Metallic', 'Normal')):
            tex = tree.nodes.new('ShaderNodeTexImage')
            tex.image = bpy.data.images.load(src.extract(name + '.png', tmp))
            tex.image.pack()
            if socket != 'Base Color':
                tex.image.colorspace_settings.name = 'Non-Color'
            output = tex.outputs['Color']
            if name == 'Normal':
                normal = tree.nodes.new('ShaderNodeNormalMap')
                tree.links.new(output, normal.inputs['Color'])
                output = normal.outputs['Normal']
            tree.links.new(output, bsdf.inputs[socket])


def rifle():
    with bpy.data.libraries.load(str(SOURCES / 'winchester-1873/rifle.blend')) as (_, data):
        data.objects = ['1873']
    ob = data.objects[0]
    bpy.context.scene.collection.objects.link(ob)
    ob.scale *= .22
    ob.location *= .22


def bundle(g):
    red, cord = M('bd3421', .55), M('c7a064', .7)
    for x, z in [(-25, 0), (0, 0), (25, 0), (-13, 21), (13, 21)]:
        C(g, x, 55, z, 12, 110, red, 2).rotation_euler.x = -pi/2
        C(g, x, -54, z, 10, 2, cord, .7).rotation_euler.x = -pi/2
    for y in (-32, 32):
        for i in range(4):
            B(g, 0, y+i*3, 10, 77, 3, 48, cord, 1.4)
    C(g, 0, 2, 30, 23, 8, M('dea350', .3, .66), 2)
    C(g, 0, 2, 38, 19, 1, 'fff2ce')
    for angle in (1.1, -.8):
        B(g, 0, 2, 40, 29, 2.5, 1, '221e1e', .3, angle)
    P(g, [(6, -19, 36), (25, -39, 42), (24, -61, 24), (0, -68, 8), (0, -51, 1)], 2, '222125')


def build(name):
    if name == 'shotgun':
        shotgun()
    elif name == 'tommy':
        thompson()
    elif name == 'revolver':
        bpy.ops.import_scene.gltf(filepath=str(SOURCES / 'sw-model10-revolver/revolver.glb'))
    elif name == 'rifle':
        rifle()
    elif name == 'twins':
        twins()
    elif name == 'dynamite':
        desk = G(None)
        desk.rotation_euler.x = pi/2
        bundle(desk)
    else:
        raise ValueError(name)


def stage(name):
    """The model in its light, framed by its real outline."""
    kit.cube.cache_clear()
    kit.material.cache_clear()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Showroom')
    kit.motor.rig(scene)
    scene.render.dither_intensity = 0
    scene.view_settings.exposure = .38
    build(name)
    bpy.context.view_layer.update()
    camera = scene.camera
    view = Vector((-.32, -1, .18)).normalized()
    orientation = (-view).to_track_quat('-Z', 'Y')
    # Frame the actual geometry, including angled grips and projecting sights.
    graph = bpy.context.evaluated_depsgraph_get()
    points = []
    for obj in scene.objects:
        if obj.type in ('MESH', 'CURVE'):
            ob = obj.evaluated_get(graph)
            transform = orientation.inverted().to_matrix().to_4x4() @ ob.matrix_world
            points.extend(transform @ v.co for v in ob.to_mesh().vertices)
            ob.to_mesh_clear()
    low, high = (Vector(map(f, zip(*points))) for f in (min, max))
    centre = orientation @ ((high + low) / 2)
    camera.location = centre + view * 12
    camera.rotation_euler = orientation.to_euler()
    extent = high - low
    camera.data.ortho_scale = 1.06 * max(extent.x, extent.y)
    scene.render.resolution_x = round(960 * extent.x / max(extent.x, extent.y))
    scene.render.resolution_y = round(960 * extent.y / max(extent.x, extent.y))
    bpy.ops.object.light_add(type='AREA', location=centre + Vector((1, 3, 4)))
    rim = bpy.context.object
    rim.data.energy, rim.data.size = 680, 4
    rim.rotation_euler = (centre - rim.location).to_track_quat('-Z', 'Y').to_euler()
    if name == 'twins':
        # A large white card reflected in the two very dark slides.
        bpy.ops.object.light_add(type='AREA', location=centre + Vector((1, -4, 0)))
        card = bpy.context.object
        card.data.energy, card.data.size = 320, 5
        card.rotation_euler = (centre - card.location).to_track_quat('-Z', 'Y').to_euler()
    return scene


def photograph(out, name):
    scene = stage(name)
    path = out / f'weapon-{name}.png'
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    kit.motor.remove_stamps(path)


if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--')+1:]
    output = Path(args[0]).resolve()
    output.mkdir(exist_ok=True, parents=True)
    for subject in args[1:] or ('shotgun', 'revolver', 'twins', 'tommy', 'rifle', 'dynamite'):
        photograph(output, subject)
