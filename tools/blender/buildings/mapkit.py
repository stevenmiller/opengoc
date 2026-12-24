# SPDX-License-Identifier: GPL-3.0-or-later
"""The map table: one Blender unit is one printed pixel of the City Plan, rooftop and marker pictures.

Coordinates are printed pixels, x to the right and y DOWN from the top left corner, z towards the
camera. A fixed sun stands at the upper left. A level surface prints its paint as written, so a paint
is a short list of screen colours, and each printed pixel of it draws one of them.
"""
from math import cos, pi, sin

import bpy

SUN = (.55, -.45, -.70)


def linear(colour):
    def channel(i):
        v = int(colour[i:i+2], 16) / 255
        return v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4
    return tuple(channel(i) for i in (0, 2, 4))


def paint(name, colours, gloss=0.0, metal=0.0, glow=0.0, grain=1.0):
    """`colours` is a string of hex values; a cell of `grain` pixels picks one at random."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, link = mat.node_tree.nodes, mat.node_tree.links.new
    shader = nodes['Principled BSDF']
    shader.inputs['Roughness'].default_value = 1 - gloss
    shader.inputs['Specular IOR Level'].default_value = gloss
    shader.inputs['Metallic'].default_value = metal
    tints = [(*linear(c), 1) for c in colours.split()]
    sockets = [shader.inputs['Base Color']]
    if glow:
        shader.inputs['Emission Strength'].default_value = glow
        sockets.append(shader.inputs['Emission Color'])
    if len(tints) == 1:
        for socket in sockets:
            socket.default_value = tints[0]
        return mat
    cell = nodes.new('ShaderNodeVectorMath')
    cell.operation = 'SCALE'
    cell.inputs['Scale'].default_value = 1 / grain
    link(nodes.new('ShaderNodeTexCoord').outputs['Object'], cell.inputs[0])
    flat = nodes.new('ShaderNodeVectorMath')
    flat.operation = 'MULTIPLY'
    flat.inputs[1].default_value = (1, 1, 0)
    link(cell.outputs[0], flat.inputs[0])
    corner = nodes.new('ShaderNodeVectorMath')
    corner.operation = 'FLOOR'
    link(flat.outputs[0], corner.inputs[0])
    noise = nodes.new('ShaderNodeTexWhiteNoise')
    noise.noise_dimensions = '3D'
    link(corner.outputs[0], noise.inputs['Vector'])
    ramp = nodes.new('ShaderNodeValToRGB')
    ramp.color_ramp.interpolation = 'CONSTANT'
    stops = ramp.color_ramp.elements
    while len(stops) < len(tints):
        stops.new(.5)
    for i, tint in enumerate(tints):
        stops[i].position = i / len(tints)
        stops[i].color = tint
    link(noise.outputs['Value'], ramp.inputs['Fac'])
    for socket in sockets:
        link(ramp.outputs['Color'], socket)
    return mat


class Sheet:
    """One mesh per picture. Every part names its paint."""
    def __init__(self):
        self.vertices, self.faces, self.inks, self.smooth = [], [], [], []

    def face(self, ink, points, smooth=False):
        i = len(self.vertices)
        self.vertices.extend(points)
        self.faces.append(tuple(range(i, i + len(points))))
        self.inks.append(ink)
        self.smooth.append(smooth)

    def poly(self, ink, points, z=0.0, h=1.0, side=None):
        """An extruded outline: points are (x, y)."""
        self.face(ink, [(x, y, z + h) for x, y in points])
        for (a, b), (c, d) in zip(points, points[1:] + points[:1]):
            self.face(side or ink, [(a, b, z), (c, d, z), (c, d, z + h), (a, b, z + h)])

    def box(self, ink, x0, y0, x1, y1, z=0.0, h=1.0, side=None):
        self.poly(ink, [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], z, h, side)

    def grid(self, ink, rows, smooth=True, closed=False):
        """A skin over rows of points; `ink` is a paint or a function of (row, column)."""
        i, wide = len(self.vertices), len(rows[0])
        for row in rows:
            self.vertices.extend(row)
        for r in range(len(rows) - 1):
            for c in range(wide if closed else wide - 1):
                d = (c + 1) % wide
                self.faces.append((i+r*wide+c, i+r*wide+d, i+(r+1)*wide+d, i+(r+1)*wide+c))
                self.inks.append(ink(r, c) if callable(ink) else ink)
                self.smooth.append(smooth)

    def ball(self, ink, x, y, z, rx, ry=None, rz=None, turn=0.0, n=24):
        ry, rz = ry or rx, rz or rx
        rows = []
        for j in range(n // 2 + 1):
            a = pi * j / (n // 2)
            row = []
            for i in range(n):
                b = 2 * pi * i / n
                u, v = rx * sin(a) * cos(b), ry * sin(a) * sin(b)
                row.append((x + u*cos(turn) - v*sin(turn), y + u*sin(turn) + v*cos(turn), z + rz*cos(a)))
            rows.append(row)
        self.grid(ink, rows, closed=True)

    def tube(self, ink, path, radius, n=12, flat=1.0):
        """A round bar along (x, y, z) points. `radius` may be one number or one per point; `flat` squashes z."""
        radii = radius if isinstance(radius, (list, tuple)) else [radius] * len(path)
        rows = []
        for i, (x, y, z) in enumerate(path):
            a, b = path[max(0, i-1)], path[min(len(path)-1, i+1)]
            dx, dy = b[0]-a[0], b[1]-a[1]
            length = (dx*dx + dy*dy) ** .5 or 1
            u, v = -dy/length, dx/length
            rows.append([(x + u*radii[i]*cos(t), y + v*radii[i]*cos(t), z + flat*radii[i]*sin(t))
                         for t in (2*pi*k/n for k in range(n))])
        self.grid(ink, rows, closed=True)
        for row in (rows[0], rows[-1]):
            self.face(ink if not callable(ink) else ink(0, 0), row)

    def disc(self, ink, x, y, r, z=0.0, h=1.0, n=40, side=None):
        self.poly(ink, [(x + r*cos(2*pi*i/n), y + r*sin(2*pi*i/n)) for i in range(n)], z, h, side)

    def ring(self, ink, x, y, outer, inner, z=0.0, h=1.0, n=48):
        """A rolled band."""
        middle, half = (outer + inner) / 2, (outer - inner) / 2
        self.grid(ink, [[(x + (middle + half*cos(a))*cos(b), y + (middle + half*cos(a))*sin(b), z + h*sin(a))
                         for a in (2*pi*k/10 for k in range(10))]
                        for b in (2*pi*i/n for i in range(n+1))], closed=True)

    def move(self, start, change):
        """Send every vertex added since `start` (len(sheet.vertices) at the time) through `change`."""
        self.vertices[start:] = [change(*v) for v in self.vertices[start:]]

    def finish(self, name, paints, offset=(0, 0)):
        mesh = bpy.data.meshes.new(name)
        dx, dy = offset
        mesh.from_pydata([(x + dx, dy - y, z) for x, y, z in self.vertices], [], self.faces)
        slots = {ink: i for i, ink in enumerate(sorted(set(self.inks)))}
        for ink in slots:
            mesh.materials.append(paints[ink])
        for polygon, ink, smooth in zip(mesh.polygons, self.inks, self.smooth):
            polygon.material_index, polygon.use_smooth = slots[ink], smooth
        mesh.update()
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj


def plain_view(scene):
    """Print paints as written, without the film curve of the street studios."""
    scene.view_settings.view_transform, scene.view_settings.look = 'Standard', 'None'


def studio(ambient=.17, key=.83, samples=12, shadows=True):
    from mathutils import Vector
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.device = 'CPU'
    scene.cycles.seed = 0
    scene.cycles.samples = samples
    scene.cycles.use_denoising = False
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.max_bounces = 2
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGBA'
    scene.render.resolution_percentage = 100
    plain_view(scene)
    scene.world = bpy.data.worlds.new('Sky')
    scene.world.use_nodes = False
    scene.world.color = (ambient,) * 3
    bpy.ops.object.light_add(type='SUN')
    sun = bpy.context.object
    # A level sheet reflects key + ambient = 1 of its paint.
    toward = Vector((SUN[0], SUN[1], SUN[2])).normalized()
    sun.data.use_shadow = shadows
    sun.data.energy, sun.data.angle = key * pi / -toward.z, .03
    sun.rotation_euler = toward.to_track_quat('-Z', 'Y').to_euler()
    bpy.ops.object.camera_add(location=(0, 0, 200))
    scene.camera = bpy.context.object
    scene.camera.data.type = 'ORTHO'
    scene.camera.data.clip_end = 500
    return scene


def photograph(scene, sheet, name, paints, size, path, samples=8, offset=(0, 0), keep=False):
    """Render a sheet on a `size` pixel square canvas, `samples` render pixels per printed pixel."""
    obj = sheet.finish(name, paints, offset)
    scene.camera.location = (offset[0] + size/2, offset[1] - size/2, 200)
    scene.camera.data.ortho_scale = size
    scene.render.resolution_x = scene.render.resolution_y = size * samples
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    mesh = obj.data
    if not keep:
        bpy.data.objects.remove(obj, do_unlink=True)
        bpy.data.meshes.remove(mesh)
