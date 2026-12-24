# SPDX-License-Identifier: GPL-3.0-or-later
"""An army pistol of the 1910s and 20s, modelled for the desks and the weapon cards. Blender 5.2.

Side view in millimetres: x runs from the muzzle (0) to the tang, z is height over the bore and the
left side faces negative y. It has the parts of the early pattern: a wide spur hammer, a long solid
trigger, a short grip safety with a small tang, a flat housing in the back strap with a lanyard loop,
low fixed sights, vertical slide grooves and walnut grips with a plain diamond round each screw.

The owner has a finer model that may be rendered but not passed on. With OPENGOC_M1911_FBX set to the
private copy of its FBX (its `textures` folder beside it), that one is laid out in the same place, size
and paints. Never copy the file here. See third_party/m1911/ATTRIBUTION.md.
"""
from math import cos, pi, sin, tau
import os
from pathlib import Path

import bpy
import bmesh
from mathutils import Matrix

LENGTH = 216.
PRIVATE = 'OPENGOC_M1911_FBX'


def paint(name, colour, rough, metal, grain=0.):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    tree = mat.node_tree
    new, link = tree.nodes.new, tree.links.new
    shader = tree.nodes['Principled BSDF']
    rgb = [(int(colour[i:i+2], 16)/255)**2.2 for i in (0, 2, 4)]
    shader.inputs['Base Color'].default_value = (*rgb, 1)
    shader.inputs['Roughness'].default_value, shader.inputs['Metallic'].default_value = rough, metal
    if grain:           # uneven polish on steel, or the figure of the wood
        spot, scale, noise, ramp = (new(n) for n in ('ShaderNodeTexCoord', 'ShaderNodeMapping', 'ShaderNodeTexNoise', 'ShaderNodeValToRGB'))
        wood = metal < .5
        scale.inputs['Scale'].default_value = (.10, .5, .028) if wood else (.03, .2, .13)
        noise.inputs['Detail'].default_value = 5
        low, high = ramp.color_ramp.elements
        low.position, high.position = .3, .72
        link(spot.outputs['Object'], scale.inputs[0])
        link(scale.outputs[0], noise.inputs['Vector'])
        link(noise.outputs['Fac'], ramp.inputs[0])
        if wood:
            low.color, high.color = (*(v*(1-grain) for v in rgb), 1), (*(min(1, v*(1+grain)) for v in rgb), 1)
            link(ramp.outputs[0], shader.inputs['Base Color'])
        else:
            low.color, high.color = ((rough-grain),)*3+(1,), ((rough+grain),)*3+(1,)
            link(ramp.outputs[0], shader.inputs['Roughness'])
    return mat


def licensed(root, file, colour):
    """The owner's model, turned to our axes, with its hammer let down and its loose magazine left out."""
    folder = file.parent/'textures'
    maps = {name: folder/f'M1911_{name}.png' for name in ('Albedo', 'Metalness', 'Roughness', 'Normal')}
    for path in (file, *maps.values()):
        if not path.is_file():
            raise FileNotFoundError(f'{PRIVATE}: missing {path.name}')
    before = set(bpy.data.objects)
    bpy.ops.wm.fbx_import(filepath=str(file))
    parts = {ob.name.split('.')[0]: ob for ob in set(bpy.data.objects)-before}
    # Blued steel and walnut in our own colours. The maps say which is which and how worn it is.
    mat = bpy.data.materials.new('Owner pistol')
    mat.use_nodes = True
    tree = mat.node_tree
    new, link = tree.nodes.new, tree.links.new
    shader, picture = tree.nodes['Principled BSDF'], {}
    for name, path in maps.items():
        node = picture[name] = new('ShaderNodeTexImage')
        node.image = bpy.data.images.load(str(path), check_existing=True)
        node.image.colorspace_settings.name = 'sRGB' if name == 'Albedo' else 'Non-Color'

    def ramp(source, stops):
        node = new('ShaderNodeValToRGB')
        for mark, (at, value) in zip(node.color_ramp.elements, stops):
            mark.position, mark.color = at, (*value, 1) if isinstance(value, tuple) else (value,)*3+(1,)
        link(source, node.inputs[0])
        return node.outputs[0]

    def blend(amount, a, b):
        node = new('ShaderNodeMix')
        node.data_type = 'RGBA'
        link(amount, node.inputs[0])
        for socket, value in ((node.inputs[6], a), (node.inputs[7], b)):
            if isinstance(value, tuple):
                socket.default_value = (*value, 1)
            else:
                link(value, socket)
        return node.outputs[2]
    rgb = lambda tone: tuple((int(tone[i:i+2], 16)/255)**2.2 for i in (0, 2, 4))
    split = new('ShaderNodeSeparateColor')
    split.mode = 'HSV'
    link(picture['Albedo'].outputs[0], split.inputs[0])
    wood = ramp(split.outputs[1], ((.45, 0.), (.60, 1.)))
    walnut = ramp(split.outputs[2], ((.25, rgb('3a1d0e')), (.75, rgb('8a5230'))))
    bare = picture['Metalness'].outputs[0]
    link(blend(wood, blend(bare, rgb(colour), rgb('9aa0a6')), walnut), shader.inputs['Base Color'])
    link(ramp(wood, ((0., .9), (1., 0.))), shader.inputs['Metallic'])
    link(ramp(picture['Roughness'].outputs[0], ((.25, .24), (.75, .46))), shader.inputs['Roughness'])
    bump = new('ShaderNodeNormalMap')
    link(picture['Normal'].outputs[0], bump.inputs['Color'])
    link(bump.outputs[0], shader.inputs['Normal'])
    size = LENGTH/.5015
    seat = Matrix.Translation((-LENGTH/2, 0, 69)) @ Matrix.Scale(size, 4) @ Matrix.Translation((.3254, 0, -.3111)) @ Matrix.Rotation(-pi/2, 4, 'Z')
    for name, ob in parts.items():
        ob.animation_data_clear()
        if name == 'm_1911_mag':
            bpy.data.objects.remove(ob, do_unlink=True)
            continue
        if name == 'm_1911_bolt_02':
            ob.rotation_euler = (pi/2, 0, 0)
        bpy.context.view_layer.update()
        ob.data = ob.data.copy()
        ob.data.transform(seat @ ob.matrix_world)
        weld = bmesh.new()
        weld.from_mesh(ob.data)
        bmesh.ops.remove_doubles(weld, verts=weld.verts, dist=.002)
        weld.to_mesh(ob.data)
        weld.free()
        ob.data.materials.clear()
        ob.data.materials.append(mat)
        ob.parent, ob.matrix_basis = root, Matrix()
    return root


def solid(verts, faces, material, root, bevel=0., segments=3, smooth=False):
    data = bpy.data.meshes.new('Pistol')
    data.from_pydata(verts, [], faces)
    clean = bmesh.new()
    clean.from_mesh(data)
    bmesh.ops.recalc_face_normals(clean, faces=clean.faces)
    clean.to_mesh(data)
    clean.free()
    data.materials.append(material)
    ob = bpy.data.objects.new('Pistol', data)
    bpy.context.scene.collection.objects.link(ob)
    ob.parent = root
    for face in data.polygons:
        face.use_smooth = smooth
    if bevel:
        rim = ob.modifiers.new('Edges', 'BEVEL')
        rim.width, rim.segments, rim.limit_method, rim.angle_limit, rim.harden_normals = bevel, segments, 'ANGLE', pi/7, True
    return ob


def slab(outline, y0, y1, material, root, bevel=.8, **kw):
    """A plate cut to a side view, between two widths."""
    n = len(outline)
    verts = [(x, y, z) for y in (y0, y1) for x, z in outline]
    faces = [tuple(range(n)), tuple(range(n, 2*n))]+[(i, (i+1) % n, (i+1) % n+n, i+n) for i in range(n)]
    return solid(verts, faces, material, root, bevel, **kw)


def rail(section, x0, x1, material, root, bevel=.6, smooth=False, back=0.):
    """A cross-section (y, z) drawn along the barrel; `back` slants its rear face."""
    n = len(section)
    verts = [(x+(back*z if x == x1 else 0), y, z) for x in (x0, x1) for y, z in section]
    faces = [tuple(range(n)), tuple(range(n, 2*n))]+[(i, (i+1) % n, (i+1) % n+n, i+n) for i in range(n)]
    return solid(verts, faces, material, root, bevel, smooth=smooth)


def round_bar(profile, z, material, root, n=48):
    """Turned steel on the bore's axis: (x, radius) from the front to the back."""
    verts = [(x, r*cos(tau*i/n), z+r*sin(tau*i/n)) for x, r in profile for i in range(n)]
    faces = [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(len(profile)-1) for i in range(n)]
    return solid(verts, faces, material, root, smooth=True)


def stud(x, z, r, side, y, height, material, root, bevel=.4, n=32):
    """A pin, button or screw standing on the side of the frame."""
    ring = [(x+r*cos(tau*i/n), z+r*sin(tau*i/n)) for i in range(n)]
    return slab(ring, side*y, side*(y+height), material, root, bevel, segments=2)


def spline(points, steps=6):
    """Catmull-Rom through a side view's points."""
    out, n = [], len(points)
    for i in range(n-1):
        a, b, c, d = (points[min(max(i+k, 0), n-1)] for k in (-1, 0, 1, 2))
        for s in range(steps):
            t = s/steps
            out.append(tuple(.5*(2*q+(r-p)*t+(2*p-5*q+4*r-v)*t*t+(3*q-p-3*r+v)*t**3) for p, q, r, v in zip(a, b, c, d)))
    return [*out, points[-1]]


# The grip leans back seventeen degrees or so. These run from under the slide to the butt.
FRONT = ((139, -20), (139.5, -36), (143, -52), (149.5, -76), (156, -99), (161, -118))
BACK = ((185, -20), (184.5, -34), (186, -50), (191, -72), (197.5, -97), (203, -119))


def grips(wood, checks, blue, bright, root):
    """Walnut panels, bowed across their width, with fine checking that stops at the diamonds."""
    def span(z):
        def at(line):
            for (x0, z0), (x1, z1) in zip(line, line[1:]):
                if z >= z1:
                    return x0+(x1-x0)*(z-z0)/(z1-z0)
            return line[-1][0]
        return at(FRONT)+4.4, at(BACK)-6.2
    top, foot = -37., -113.
    screws = [(sum(span(z))/2, z) for z in (-46., -104.)]
    rows, cols = 40, 18
    for side in (-1, 1):
        def lift(u, v):
            return 11.4+5.2*(1-abs(2*u-1)**2.6)**.7*min(1, .35+min(v, 1-v)*9)
        verts, faces = [], []
        for j in range(rows+1):
            v = j/rows
            z = top+(foot-top)*v
            x0, x1 = span(z)
            # The front corner is rounded away from the trigger finger, the rear one from the safety.
            x0 += 3.5*max(0, 1-v*8)**2
            x1 -= 6*max(0, 1-v*7)**2
            for i in range(cols+1):
                u = i/cols
                verts.append((x0+(x1-x0)*u, side*lift(u, v), z))
        w = cols+1
        faces = [(j*w+i, j*w+i+1, (j+1)*w+i+1, (j+1)*w+i) for j in range(rows) for i in range(cols)]
        rim = [i for i in range(w)]+[j*w+cols for j in range(1, rows+1)]+[rows*w+i for i in range(cols-1, -1, -1)]+[j*w for j in range(rows-1, 0, -1)]
        base = len(verts)
        verts += [(verts[i][0], side*9., verts[i][2]) for i in rim]
        faces += [(rim[i], rim[(i+1) % len(rim)], base+(i+1) % len(rim), base+i) for i in range(len(rim))]
        solid(verts, faces, wood, root, smooth=True)
        verts, faces = [], []
        for j in range(56):
            v = .05+.90*(j+.5)/56
            z = top+(foot-top)*v
            x0, x1 = span(z)
            for i in range(26):
                u = .10+.80*(i+.5*(j % 2)+.25)/26
                x = x0+(x1-x0)*u
                if any(abs(x-sx)/8.4+abs(z-sz)/12.6 < 1 for sx, sz in screws):
                    continue
                y, m = lift(u, v), len(verts)
                for dx, dz in ((-.62, 0), (0, .68), (.62, 0), (0, -.68)):
                    verts.append((x+dx, side*(y-.05), z+dz))
                verts.append((x, side*(y+.55), z))
                faces += [(m+s, m+(s+1) % 4, m+4) for s in range(4)]
        solid(verts, faces, checks, root)
        for x, z in screws:
            stud(x, z, 3.5, side, 15.2, 2.0, blue, root)
            slab([(x-2.9, z-.9), (x+2.7, z+.3), (x+2.9, z+.9), (x-2.7, z-.3)], side*17.0, side*17.35, bright, root, 0)


def contour(root, back=1):
    """An unseen skin with the pistol's outline, to draw a line round. It stands behind the pistol, towards `back` on
    its own y axis, so that no black shows through the grooves."""
    verts, faces = [], []
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    for ob in root.children:
        if ob.hide_render:
            continue
        shape = ob.evaluated_get(graph)
        data = shape.to_mesh()
        start = len(verts)
        verts += [tuple(ob.matrix_basis @ v.co) for v in data.vertices]
        faces += [tuple(start+i for i in f.vertices) for f in data.polygons]
        shape.to_mesh_clear()
    clear = bpy.data.materials.new('Contour')
    clear.use_nodes = True
    tree = clear.node_tree
    tree.links.new(tree.nodes.new('ShaderNodeBsdfTransparent').outputs[0], tree.nodes['Material Output'].inputs['Surface'])
    skin = solid(verts, faces, clear, root, smooth=True)
    join = skin.modifiers.new('Skin', 'REMESH')
    join.mode, join.voxel_size = 'VOXEL', 1.6
    ease = skin.modifiers.new('Ease', 'SMOOTH')
    ease.factor, ease.iterations = .5, 4
    skin.location.y = 40*back
    skin.visible_shadow = skin.visible_diffuse = skin.visible_glossy = False
    return skin


def build(parent=None, blue=('2b2b2c', '343433')):
    """The pistol under one empty, muzzle towards negative x, about its own middle. `blue` is the steel and its flats."""
    root = bpy.data.objects.new('Army pistol', None)
    bpy.context.scene.collection.objects.link(root)
    root.parent = parent
    if os.environ.get(PRIVATE):
        return licensed(root, Path(os.environ[PRIVATE]), blue[1])
    blue, flat = paint('Blued steel', blue[0], .30, .92, .09), paint('Blued flats', blue[1], .36, .90, .10)
    dark, groove = paint('Shadow', '0c0e12', .55, .5), paint('Worn ridge', '565c64', .34, .9)
    bright = paint('Bright steel', '8d939a', .28, .95, .08)
    wood, checks = paint('Walnut', '4c2915', .42, 0, .45), paint('Checking', '5e3519', .5, 0, .3)

    # Slide: flat sides under a rounded back, the spring tunnel below its front.
    dome = [(11.6*cos(pi*i/14), 3.6+8.0*sin(pi*i/14)) for i in range(15)]
    slide = rail([(-11.6, -9.2), *[(-y, z) for y, z in dome], (11.6, -9.2)], 2.5, 188, blue, root, .55, back=-.10)
    for side in (-1, 1):
        slab([(5, -7.6), (184, -7.6), (184, 3.0), (5, 3.0)], side*11.3, side*11.75, flat, root, .3)
    tunnel = [(8.8*cos(pi+pi*i/12), -14.0+8.0*sin(pi+pi*i/12)) for i in range(13)]
    rail([(-8.8, -8), *tunnel, (8.8, -8)], 2.5, 53, blue, root, .5)
    for i in range(15):
        x = 156+1.95*i
        for side in (-1, 1):
            slab([(x, -7.4), (x+.8, -7.4), (x+.8, 5.2), (x, 5.2)], side*11.72, side*12.05, dark, root, 0)
            slab([(x+.8, -7.4), (x+1.35, -7.4), (x+1.35, 5.2), (x+.8, 5.2)], side*11.72, side*12.18, groove, root, 0)
    # Bushing, muzzle and spring plug, with the dark bore.
    round_bar([(2.6, 9.6), (.8, 9.6), (.4, 9.0), (.4, 7.4)], 0, blue, root)
    round_bar([(2, 7.2), (-1.2, 7.2), (-1.8, 6.5), (-1.8, 5.8), (6, 5.7), (6, 0)], 0, bright, root)
    round_bar([(1.0, 5.7), (.9, 5.4), (.9, 0)], 0, dark, root)
    round_bar([(2.6, 6.2), (1.0, 6.2), (.7, 5.6), (.7, 0)], -14.2, bright, root)
    # The port shows the barrel hood at the top of the slide and on the right.
    cutter = slab([(101, 3.4), (137, 3.4), (137, 20), (101, 20)], -3.4, 20, dark, root, 0)
    cutter.hide_render = True
    port = slide.modifiers.new('Port', 'BOOLEAN')
    port.object, port.operation, port.solver = cutter, 'DIFFERENCE', 'EXACT'
    slide.modifiers.move(1, 0)
    round_bar([(100, 0), (100, 9.2), (138, 9.2), (138, 0)], 1.4, bright, root)
    # Low fixed sights.
    slab([(8.5, 11), (17, 11), (15.6, 13.6), (12, 14.2)], -1.1, 1.1, blue, root, .4)
    for y0, y1 in ((-7.4, -1.4), (1.4, 7.4)):
        slab([(172, 10.6), (181.5, 10.6), (181, 15), (176.5, 15), (172.5, 12.4)], y0, y1, blue, root, .5)
    slab([(172, 10.6), (181.5, 10.6), (181.2, 12.6), (172.6, 12.2)], -7.4, 7.4, blue, root, .4)

    # Frame: dust cover, rails and the grip in one plate.
    frame = [(53.5, -9.6), (189, -9.6), (190, -14), *BACK, *[(206, -121.5), (205, -123), (162, -121)], *reversed(FRONT), (134, -21.4), (100, -21.4),
             (60, -21.4), (55, -20)]
    slab(frame, -9.6, 9.6, blue, root, 2.0, segments=4)
    slab([(54, -9.6), (188.5, -9.6), (189, -14.6), (150, -15.6), (120, -15.6), (54, -14.8)], -11.0, 11.0, flat, root, .7)
    guard = spline([(97, -20), (99.5, -27), (102.5, -36), (108, -43), (117, -46.6), (128, -47), (137, -45.6), (144, -43.4)], 7)
    inner = spline([(143, -39.6), (136, -41.6), (127, -42.8), (117.5, -42.6), (110.6, -39.6), (106, -33.6), (103.4, -26.6), (101.6, -20)], 7)
    slab([*guard, *inner], -5.0, 5.0, blue, root, 1.3, segments=3)
    # A long trigger with a solid face, checked where the finger lies.
    slab([*spline([(119.5, -20), (117.2, -26), (116.8, -32), (118.6, -38.6), (120.2, -41)], 5), (123.4, -41), (127.5, -36), (140, -33), (140, -20)], -4.1, 4.1, flat, root, .8)
    for i in range(7):
        slab([(116.9, -26.2-1.7*i), (117.8, -26.2-1.7*i), (117.8, -27-1.7*i), (116.9, -27-1.7*i)], -3.2, 3.2, dark, root, 0)

    # A wide spur hammer, let down on the slide.
    slab([*spline([(187.6, 5.2), (190.2, 9.4), (195, 11.0), (201, 9.6), (206.6, 9.8), (209.4, 8.2)], 4), *spline([(209, 6.6), (204, 5.2), (199.4, 2.0), (197.4, -3), (197, -10)], 4), (187.8, -10)],
         -3.9, 3.9, flat, root, 1.0)
    for i in range(6):
        x = 200.4+1.45*i
        slab([(x, 9.4), (x+.6, 9.4), (x+.6, 10.3), (x, 10.3)], -3.5, 3.5, bright, root, 0)
    # A short, flat grip safety: a small tang and a low swelling in the palm.
    slab([*spline([(186, -9.8), (194, -8.6), (203, -7.4), (210.4, -8.4), (213.8, -11.2)], 5),
          *spline([(212.6, -13.8), (205, -14.6), (197.6, -18.4), (192.6, -25), (190.6, -34), (190.4, -46), (189.6, -57)], 5), (182, -57), (180, -30)], -6.8, 6.8, flat, root, 1.6)
    # Flat housing behind the magazine, with its lanyard loop.
    slab([(186.6, -58), (190.4, -58), (206.6, -117.5), (207.4, -122), (199, -122)], -6.4, 6.4, blue, root, .9)
    for i in range(18):
        x, z = 191.6+.83*i, -63-3.06*i
        slab([(x-.5, z+.6), (x+.7, z+.3), (x+.4, z-.7), (x-.8, z-.4)], -5.6, 5.6, bright, root, 0)
    loop = [(203+4.4*cos(t), -124.6+4.0*sin(t)) for t in (pi+pi*i/14 for i in range(15))]
    slab([*loop, *[(203+(x-203)*.60, -124.6+(z+124.6)*.60) for x, z in reversed(loop)]], -1.6, 1.6, bright, root, .5)
    slab([(162.5, -120.6), (200, -122.4), (200, -125.4), (162.5, -123.6)], -7.0, 7.0, bright, root, .8)

    # Controls on the left: slide stop, magazine catch and thumb safety. Pins go right through.
    slab([(105, -7.6), (131, -8.8), (139, -7.4), (146.5, -8.2), (147, -12.4), (139, -14.0), (128, -13.0), (106, -13.4), (103, -10.6)], -11.0, -13.6, flat, root, .7)
    for i in range(5):
        slab([(139.6+1.35*i, -8.6), (140.2+1.35*i, -8.6), (140.2+1.35*i, -12.6), (139.6+1.35*i, -12.6)], -13.6, -14.0, bright, root, 0)
    slab([(166, -8.8), (178, -7.2), (188, -8.8), (191, -12.4), (186, -19), (180.6, -18.6), (177.4, -13.4), (167.4, -12.4)], -10.8, -13.0, flat, root, .7)
    slab([(166.6, -8.8), (176.4, -7.8), (176.4, -11.6), (166.8, -12)], -13.0, -15.2, blue, root, .8)
    for side in (-1, 1):
        stud(144.6, -30.6, 4.3, side, 9.4, 3.0, flat, root)
        for x, z, r in ((108.5, -11.4, 2.3), (172, -20.5, 1.9), (190, -14.6, 2.1), (201.4, -112.6, 1.9)):
            stud(x, z, r, side, 9.5 if z < -16 else 11.4, 1.0, bright, root, .25)
    stud(144.6, -30.6, 2.9, -1, 12.3, .35, dark, root, 0)
    grips(wood, checks, blue, bright, root)
    for part in root.children:
        part.matrix_basis = Matrix.Translation((-LENGTH/2, 0, 55)) @ part.matrix_basis
    return root
