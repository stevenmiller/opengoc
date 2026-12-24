# SPDX-License-Identifier: GPL-3.0-or-later
"""Six illustrated organiser keys, modelled on the pixel grid they are printed on.

Run in Blender 5.2: -P key_models.py -- STUDIO [subject ...]

One Blender unit is ONE PRINTED PIXEL. The camera is level and orthographic, X runs
right and Z runs up from the middle of the canvas, so a rung, a cross or a stroke that
sits on whole units lands on whole pixels. Each subject is staged twice, not shrunk:
the large cut for the 800 book (36 px canvas) and a plainer, heavier small cut for the
640 book (24 px canvas). key_print.py takes the well out of the middle of the canvas.
"""
from math import cos, hypot, pi, radians, sin
from pathlib import Path
import sys

import bpy
from mathutils import Matrix, Vector

sys.path.append(str(Path(__file__).resolve().parent))
import dollar as sign

if __name__ == '__main__':
    sys.modules['key_models'] = sys.modules[__name__]       # lieutenant.py works in our scene

SIDE = 432                          # master size of either cut
CANVAS = {'large': 36, 'small': 24}  # printed pixels across it
INK = '#1c1210'

coll = scene = None
inks = {}


# --- materials -------------------------------------------------------------

def linear(colour):
    rgb = [int(colour[i:i+2], 16)/255 for i in (1, 3, 5)]
    return tuple(v/12.92 if v <= .04045 else ((v+.055)/1.055)**2.4 for v in rgb)


def ink(colour, rough=.55, metal=0., glow=0.):
    """Paint by the colour wanted on the page. `glow` keeps a flat mark flat."""
    tag = colour, rough, metal, glow
    if tag in inks:
        return inks[tag]
    mat = bpy.data.materials.new(colour)
    mat.use_nodes = True
    shader = mat.node_tree.nodes['Principled BSDF']
    shader.inputs['Base Color'].default_value = (*linear(colour), 1)
    shader.inputs['Roughness'].default_value = rough
    shader.inputs['Metallic'].default_value = metal
    if glow:
        shader.inputs['Emission Color'].default_value = (*linear(colour), 1)
        shader.inputs['Emission Strength'].default_value = glow
        shader.inputs['Base Color'].default_value = (*(v*(1-glow) for v in linear(colour)), 1)
        shader.inputs['Specular IOR Level'].default_value = .1
    inks[tag] = mat
    return mat


def foil(*stops):
    """Polished metal as a printer draws it: one ink per angle to the key light."""
    tag = 'foil', stops
    if tag in inks:
        return inks[tag]
    mat = bpy.data.materials.new('Foil')
    mat.use_nodes = True
    tree = mat.node_tree
    tree.nodes.clear()
    geo, dot, ramp, glow, out = (tree.nodes.new(n) for n in (
        'ShaderNodeNewGeometry', 'ShaderNodeVectorMath', 'ShaderNodeValToRGB', 'ShaderNodeEmission',
        'ShaderNodeOutputMaterial'))
    dot.operation = 'DOT_PRODUCT'
    dot.inputs[1].default_value = Vector((-.55, -.55, .63)).normalized()
    link = tree.links.new
    link(geo.outputs['Normal'], dot.inputs[0])
    link(dot.outputs['Value'], ramp.inputs['Fac'])
    link(ramp.outputs['Color'], glow.inputs['Color'])
    link(glow.outputs[0], out.inputs['Surface'])
    marks = ramp.color_ramp.elements
    while len(marks) < len(stops):
        marks.new(.5)
    for mark, (at, colour) in zip(marks, stops):
        mark.position, mark.color = at, (*linear(colour), 1)
    inks[tag] = mat
    return mat


def keyline():
    """An inverted hull: only its far side shows, and only to the camera."""
    colour = INK
    tag = 'line', colour
    if tag in inks:
        return inks[tag]
    mat = bpy.data.materials.new('Keyline')
    mat.use_nodes = True
    tree = mat.node_tree
    tree.nodes.clear()
    add = tree.nodes.new
    geo, path, less = add('ShaderNodeNewGeometry'), add('ShaderNodeLightPath'), add('ShaderNodeMath')
    clear, line, mix, out = (add('ShaderNodeBsdfTransparent'), add('ShaderNodeEmission'),
                             add('ShaderNodeMixShader'), add('ShaderNodeOutputMaterial'))
    line.inputs['Color'].default_value = (*linear(colour), 1)
    less.operation, less.use_clamp = 'SUBTRACT', True
    link = tree.links.new
    link(path.outputs['Is Camera Ray'], less.inputs[0])
    link(geo.outputs['Backfacing'], less.inputs[1])
    link(less.outputs[0], mix.inputs['Fac'])
    link(clear.outputs[0], mix.inputs[1])
    link(line.outputs[0], mix.inputs[2])
    link(mix.outputs[0], out.inputs['Surface'])
    inks[tag] = mat
    return mat


# --- shapes ----------------------------------------------------------------

def mesh(points, faces, material, root=None, smooth=False, line=.5, bevel=0., segments=2):
    data = bpy.data.meshes.new('Key')
    data.from_pydata([tuple(p) for p in points], [], faces)
    data.validate()
    obj = bpy.data.objects.new('Key', data)
    coll.objects.link(obj)
    data.materials.append(material)
    obj.parent = root
    for face in data.polygons:
        face.use_smooth = smooth
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(data)
    bm.free()
    if bevel:
        rim = obj.modifiers.new('Edge', 'BEVEL')
        rim.width, rim.segments, rim.limit_method, rim.angle_limit = bevel, segments, 'ANGLE', radians(40)
    if line:
        outline(obj, line)
    return obj


def outline(obj, width):
    scale, up = 1, obj.parent
    while up:
        scale, up = scale*up.scale.x, up.parent
    hull = obj.modifiers.new('Keyline', 'SOLIDIFY')
    hull.thickness, hull.offset, hull.use_flip_normals = width/scale, 1, True
    hull.use_rim, hull.material_offset = False, 1
    obj.data.materials.append(keyline())


def fuse(parts, voxel, material, root=None, line=.5, soften=4):
    """Model in clay: join overlapping lumps into one skin."""
    bpy.ops.object.select_all(action='DESELECT')
    for part in parts:
        part.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    obj = bpy.context.object
    obj.data.materials.clear()
    obj.data.materials.append(material)
    obj.parent = root
    clay = obj.modifiers.new('Clay', 'REMESH')
    clay.mode, clay.voxel_size, clay.use_smooth_shade = 'VOXEL', voxel, True
    rub = obj.modifiers.new('Rub', 'SMOOTH')
    rub.factor, rub.iterations = .5, soften
    if line:
        outline(obj, line)
    return obj


def loft(rings, material, root=None, axis='z', square=1., n=40, **kw):
    """Elliptical rings (position, centre a, centre b, radius a, radius b).

    axis z: a is X and b is Y. axis x: a is Y and b is Z.
    """
    def bend(v):
        return (1 if v >= 0 else -1)*abs(v)**square
    points = []
    for at, ca, cb, ra, rb in rings:
        for i in range(n):
            t = 2*pi*i/n
            a, b = ca+ra*bend(cos(t)), cb+rb*bend(sin(t))
            points.append((a, b, at) if axis == 'z' else (at, a, b))
    faces = [(k*n+i, k*n+(i+1) % n, (k+1)*n+(i+1) % n, (k+1)*n+i) for k in range(len(rings)-1) for i in range(n)]
    faces += [tuple(range(n)), tuple(range((len(rings)-1)*n, len(rings)*n))]
    kw.setdefault('smooth', True)
    return mesh(points, faces, material, root, **kw)


def plate(profile, y, depth, material, root=None, bevel=.25, **kw):
    """A cut sheet facing the viewer. `y` is its front face."""
    n = len(profile)
    points = [(x, y+d, z) for d in (0, depth) for x, z in profile]
    faces = [tuple(range(n)), tuple(range(n, 2*n))]
    faces += [(i, (i+1) % n, (i+1) % n+n, i+n) for i in range(n)]
    return mesh(points, faces, material, root, bevel=bevel, **kw)


def ball(at, size, material, root=None, **kw):
    rows, n = 14, 28
    points = [(at[0]+size[0]*sin(pi*j/rows)*cos(2*pi*i/n), at[1]+size[1]*sin(pi*j/rows)*sin(2*pi*i/n),
               at[2]+size[2]*cos(pi*j/rows)) for j in range(1, rows) for i in range(n)]
    faces = [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(rows-2) for i in range(n)]
    faces += [tuple(range(n)), tuple(range((rows-2)*n, (rows-1)*n))]
    return mesh(points, faces, material, root, smooth=True, **kw)


def curve(points, steps=10, closed=False):
    """Catmull-Rom through 2D or 3D points."""
    pts = [Vector(p) for p in points]
    n = len(pts)
    out = []
    for i in range(n if closed else n-1):
        a, b, c, d = (pts[(i+k) % n] if closed else pts[min(max(i+k, 0), n-1)] for k in (-1, 0, 1, 2))
        for s in range(steps):
            t = s/steps
            out.append(.5*(2*b+(c-a)*t+(2*a-5*b+4*c-d)*t*t+(3*b-a-3*c+d)*t**3))
    if not closed:
        out.append(pts[-1])
    return out


def cord(points, radius, material, root=None, n=12, closed=False, **kw):
    """A round tube. `radius` may be a function of 0..1 along it."""
    path = [Vector(p) for p in points]
    size = radius if callable(radius) else lambda t: radius
    m, verts = len(path), []
    for i, p in enumerate(path):
        ahead = path[(i+1) % m if closed else min(i+1, m-1)]
        back = path[(i-1) % m if closed else max(i-1, 0)]
        way = (ahead-back).normalized()
        side = way.cross(Vector((0, 1, 0)))
        side = side.normalized() if side.length > 1e-4 else Vector((1, 0, 0))
        up = side.cross(way)
        r = size(i/(m-1))
        verts += [p+r*(cos(2*pi*k/n)*side+sin(2*pi*k/n)*up) for k in range(n)]
    faces = [(i*n+k, i*n+(k+1) % n, (i+1) % m*n+(k+1) % n, (i+1) % m*n+k)
             for i in range(m if closed else m-1) for k in range(n)]
    if not closed:
        faces += [tuple(range(n)), tuple(range((m-1)*n, m*n))]
    return mesh(verts, faces, material, root, smooth=True, **kw)


def cast(path, widths, y, depth, chamfer, material, root=None, **kw):
    """A stroke of cast metal: flat face, bevelled shoulders, one width per point."""
    verts, n = [], 6
    for i, p in enumerate(path):
        way = (path[min(i+1, len(path)-1)]-path[max(i-1, 0)]).normalized()
        nx, nz = -way.y, way.x
        w = widths[i]/2
        for s, d in ((-w, depth), (-w, chamfer), (-w+chamfer, 0), (w-chamfer, 0), (w, chamfer), (w, depth)):
            verts.append((p.x+nx*s, y+d, p.y+nz*s))
    faces = [(i*n+k, i*n+(k+1) % n, (i+1)*n+(k+1) % n, (i+1)*n+k) for i in range(len(path)-1) for k in range(n)]
    faces += [tuple(range(n)), tuple(range((len(path)-1)*n, len(path)*n))]
    return mesh(verts, faces, material, root, **kw)


def lit_gold():
    """The bar of a golden sign: a shade up from its S."""
    return foil((.02, '#94500e'), (.30, '#d0862a'), (.52, '#fbc436'), (.66, '#ffdc6a'), (.90, '#fff4c4'))


def dollar(x, z, rx, rz, width, metal, root=None, y=-2.2, depth=4.4, chamfer=1., line=.7, reach=sign.REACH, bar=None,
           bar_width=None, proud=None):
    """The one dollar sign of every scene (dollar.py): the S, then the bar across its face.

    The bar must stand in front. Its keyline falls behind the S, so it is dark in the bowls and
    leaves the crossings whole; `bar` gives it a lighter metal to keep it in sight there.
    """
    path = [Vector(p) for p in sign.bowls(x, z, rx, rz, 8)]
    n = len(path)-1
    cast(path, [width*(1+.12*max(0, 1-abs(i/n-.5)/.16)) for i in range(n+1)], y, depth, chamfer, metal, root, line=line)
    bar_width = bar_width or .74*width
    return cast([Vector(p) for p in sign.bar(x, z, rz, reach)], [bar_width]*2, y-(proud or .35*chamfer), depth,
                min(chamfer*.5, bar_width*.3), bar or metal, root, line=line)


def seat(at=(0, 0, 0), scale=1., turn=(0, 0, 0)):
    root = bpy.data.objects.new('Seat', None)
    coll.objects.link(root)
    root.location, root.scale = at, (scale,)*3
    root.rotation_euler = [radians(v) for v in turn]
    return root


# --- the figures -----------------------------------------------------------

def suit(root, coat, shirt, tie, skin, fine=True, line=.55):
    # coat: broad padded shoulders, then lapels over a shirt front
    loft([(-5.2, 0, .1, 2.72, 1.2), (-2.9, 0, .1, 2.62, 1.15), (-2.35, 0, .1, 2.42, 1.05), (-1.98, 0, .1, 1.75, .85),
          (-1.72, 0, .1, .85, .6)], coat, root, square=.86, line=line)
    loft([(-2.2, 0, .1, .62, .6), (-1., 0, .1, .56, .58)], skin, root, line=0)
    plate([(-.80, -1.62), (.80, -1.62), (.50, -2.4), (0, -4.6), (-.50, -2.4)], -1.12, .5, ink(shirt), root, .05, line=0)
    plate([(-.24, -1.70), (.24, -1.70), (.16, -2.0), (.32, -4.4), (-.32, -4.4), (-.16, -2.0)], -1.24, .2, ink(tie),
          root, .05, line=.3 if fine else 0)
    for s in (-1, 1):
        plate([(s*.62, -1.52), (s*1.16, -1.86), (s*1.42, -2.42), (s*1.02, -2.55), (s*1.12, -2.86), (s*.12, -4.6),
               (s*.20, -3.6), (s*.52, -2.2)], -1.30, .3, coat, root, .06, line=.35)


def skull(root, skin, eyes=False, line=.55):
    # head: skull, jaw, ears and nose rubbed into one piece of clay
    lumps = [loft([(-1.36, 0, -.16, .40, .46), (-1.18, 0, -.10, .62, .74), (-.78, 0, -.03, .85, .93),
                   (-.15, 0, 0, .97, 1.), (.45, 0, 0, 1., 1.03), (.95, 0, .04, .86, .92), (1.2, 0, .06, .5, .6)],
                  skin, square=.92, line=0)]
    lumps += [ball((s*1.02, .06, -.16), (.17, .22, .34), skin, line=0) for s in (-1, 1)]
    lumps += [loft([(-.52, 0, -1.02, .25, .24), (-.40, 0, -1.10, .27, .30), (.05, 0, -1.0, .14, .18),
                    (.30, 0, -.93, .10, .12)], skin, line=0)]
    lumps += [ball((s*.46, -.74, -.42), (.34, .26, .28), skin, line=0) for s in (-1, 1)]
    lumps += [ball((0, -.82, -1.16), (.34, .24, .20), skin, line=0)]
    fuse(lumps, .05, skin, root, line=line)
    if eyes:
        small_eyes(root)


def small_eyes(root):
    """Eyes for a face too small to sculpt: a pale slip under a heavy lid, a pupil, and the brow."""
    dark = ink('#2a1710', .8)
    for s in (-1, 1):
        ball((s*.44, -.91, -.05), (.27, .12, .13), ink('#e6d8c4', .5, glow=.25), root, line=0)
        ball((s*.44, -1.00, -.05), (.14, .09, .13), dark, root, line=0)
        cord(curve([(s*.14, -.98, .03), (s*.42, -1.04, .13), (s*.74, -.90, .02)], 5), .062, dark, root, line=0)
        cord(curve([(s*.14, -1.0, .27), (s*.46, -1.0, .36), (s*.82, -.82, .28)], 5), lambda t: .085-.04*t, dark, root, line=0)


def fedora(root, felt, band, tilt=(0, 0, 0), lift=0., line=.55):
    top = seat((0, 0, .62+lift), 1, tilt)
    top.parent = root
    n, rim = 48, []
    for r, h in ((.90, .02), (1.30, -.02), (1.66, 0), (1.72, .05), (1.66, .10), (1.28, .10), (.9, .12)):
        for i in range(n):
            t = 2*pi*i/n
            # snap the brim down in front and curl it up at the sides
            curl = max(0, (r-.95)/.8)
            rim.append((r*cos(t), .94*r*sin(t), h+curl*(.24*cos(t)**2-.13*max(0, -sin(t))-.02)))
    faces = [(k*n+i, k*n+(i+1) % n, (k+1)*n+(i+1) % n, (k+1)*n+i) for k in range(6) for i in range(n)]
    outline(mesh(rim, faces, felt, top, smooth=True, line=0), line)
    crown = [(0, 0, 0, 1.03, 1.06), (.34, 0, 0, 1.0, 1.03), (.86, 0, .02, .90, .98), (1.10, 0, .04, .78, .88),
             (1.17, 0, .05, .62, .74), (1.02, 0, .05, .30, .52)]
    loft(crown, felt, top, square=.9, line=line)
    loft([(.05, 0, 0, 1.07, 1.10), (.38, 0, 0, 1.045, 1.075)], band, top, square=.9, line=0, smooth=True)


def man(root, coat, felt, band, skin, shirt='#efe4c8', tie='#a32a1c', hat=(0, 0, 0), lift=0., fine=True,
        eyes=False):
    """Head and shoulders. The head is two units wide with its eyes at zero. `eyes` is the paint of a sculpted face."""
    suit(root, coat, shirt, tie, skin, fine)
    if eyes:
        import order_models
        order_models.face(root, eyes, None, 0, 2*root.scale.x, {})
    else:
        skull(root, skin)
    fedora(root, felt, band, hat, lift)


# --- the six keys ----------------------------------------------------------

def boot(small):
    # A work boot on the end of a kick. Heel and toe set the length of the well.
    k = .75 if small else 1.1
    line = .8 if small else .55
    root = seat((-1.4, 0, -4.6) if not small else (-1.2, 0, -3.6), k, (0, -22, 0))
    hide, dark, sole = ink('#b4571f', .42), ink('#7c3114', .45), ink('#2a1c18', .6)
    # foot along X: heel at -7, toe at 14
    foot = loft([(-7.0, 0, 1.8, 2.6, 2.6), (-6.2, 0, 2.6, 3.9, 3.6), (-3, 0, 3.6, 4.3, 4.6), (1, 0, 3.6, 4.2, 4.6),
                 (4, 0, 2.7, 4.1, 3.7), (7, 0, 2.0, 4.3, 3.0), (10, 0, 1.8, 4.3, 2.8), (12.2, 0, 1.5, 3.7, 2.4),
                 (13.6, 0, 1.0, 2.2, 1.5)], hide, axis='x', square=.86, line=0)
    shaft = loft([(1, -2.4, 0, 4.6, 4.2), (6, -2.7, 0, 4.4, 4.1), (10, -3.1, 0, 4.7, 4.3), (14.5, -3.4, 0, 5.0, 4.5)],
                 hide, square=.9, line=0)
    fuse([foot, shaft], .3, hide, root, line=line, soften=8)
    # sole: a welt of pale stitching over black rubber, with a stepped heel
    def slab(x0, x1, z0, z1, mat, grow=0.):
        prof = [(x0-grow, z0), (x1+grow*.4, z0), (x1+grow+.9, z1), (x0-grow-.3, z1)]
        return plate(prof, -4.9-grow, 9.8+2*grow, mat, root, .3, line=line)
    slab(-7.2, 13.2, -2.3, -.7, sole)
    slab(-7.2, -1.8, -4.4, -2.0, sole)
    plate([(-7.3, -.95), (14.2, -.95), (14.2, -.05), (-7.3, -.05)], -5.1, 10, ink('#e2b877'), root, .15, line=0)
    # toe cap and the shadowed tongue behind the laces
    if not small:
        cord(curve([(8.3, -4.4, .2), (7.6, -4.5, 2.2), (7.8, -3.0, 4.6), (8.0, 0, 5.2)]), .34, dark, root, line=0)
        cord(curve([(-7.0, -3.4, .4), (-3.2, -4.8, 2.2), (-1.6, -4.7, 7), (-1.8, -4.4, 13.4)]), .30, dark, root, line=0)
    laces = ink('#f7e7c0', .7, glow=.25)
    for x, z in ([(1.4, 11.8), (1.4, 8.9), (2.2, 6.0)] if small else [(1.3, 11.9), (1.3, 9.0), (2.4, 6.3)]):
        w = .95 if small else .75
        cord([(x-3.0, -3.9, z-.5), (x-.7, -2.9, z), (x+.5, -.6, z+.1)], w, laces, root, line=0)
    # charcoal trouser leg with a turn-up
    cloth, cuff = ink('#39424c', .8), ink('#515c66', .8)
    loft([(13.4, -3.4, 0, 6.6, 5.6), (17.0, -3.6, 0, 6.8, 5.8)], cuff, root, square=.85, line=line)
    loft([(16, -3.6, 0, 6.0, 5.2), (34, -5.0, 0, 7.4, 6.2)], cloth, root, square=.85, line=line)


def cross(x, z, arm, thick, y, material):
    """An upright X of whole-pixel steps: never let the head's tilt rotate it."""
    a, t = arm, thick
    prof = [(0, t), (a-t/2, a+t/2), (a+t/2, a-t/2), (t, 0), (a+t/2, -a+t/2), (a-t/2, -a-t/2), (0, -t),
            (-a+t/2, -a-t/2), (-a-t/2, -a+t/2), (-t, 0), (-a-t/2, a-t/2), (-a+t/2, a+t/2)]
    obj = plate([(x+u, z+v) for u, v in prof], y, .3, material, None, 0, line=0)
    obj.visible_shadow = False


def fallen(small):
    navy = ink('#33465e', .8)
    skin = ink('#eac09a', .7, glow=.42)
    felt = ink('#6d4a30', .85)
    s = 5.4 if small else 7.9
    root = seat((-.5, 0, 1.5) if small else (-.5, 0, 1.0), s, (0, -7, 0))
    man(root, navy, felt, ink('#1d1a1c', .7), skin, tie='#b22a1b', hat=(-16, 8, 0), lift=.12, fine=not small)
    # crossed out
    black = ink('#0e0c10', 1, glow=.6)
    if small:
        for x, z in ((-3.5, 1.5), (2.5, 1.5)):
            cross(x, z, 2., 1., -30, black)
    else:
        for x, z in ((-4.5, .5), (3.5, 1.5)):
            cross(x, z, 2.8, 1.4, -30, black)
    # a slack mouth and the tongue out of its corner
    cord(curve([(-.42, -1.06, -.84), (0, -1.16, -.76), (.44, -1.06, -.80)]), .09, ink('#4a1c14'), root, line=0)
    if not small:
        ball((.24, -1.12, -.98), (.17, .10, .20), ink('#d2301f', .5, glow=.4), root, line=.2)


def ladder(small):
    wood = ink('#c9995a', .5)
    red = ink('#c5281a', .38)
    line = .8
    if small:
        cx, top, foot, half0, half1, rail, ys = -4.5, 9.4, -8.6, 3.4, 4.4, 1.9, (6, .5, -5)
        rung = .95
    else:
        cx, top, foot, half0, half1, rail, ys = -7.0, 14.0, -13.4, 4.5, 6.6, 2.7, (10, 3.5, -3, -9.5)
        rung = 1.1
    for z in ys:
        half = half0+(half1-half0)*(top-z)/(top-foot)
        cord([(cx-half, 0, z), (cx+half, 0, z)], rung, wood, line=line)
    for s in (-1, 1):
        a, b = cx+s*half0, cx+s*half1
        plate([(a-rail/2, top), (a+rail/2, top), (b+rail/2, foot), (b-rail/2, foot)], -2.0, 3.2, wood, None, .55,
              line=line)
        if not small:
            for z in ys:
                x = cx+s*(half0+(half1-half0)*(top-z)/(top-foot))
                ball((x, -2.0, z), (.62, .5, .62), ink('#5b3216', .5), line=0)
    # one fat enamel arrow, on the grid
    if small:
        ax, w, head, t, n, b = 5.5, 1.5, 4.0, 7.4, -1.6, -7.8
    else:
        ax, w, head, t, n, b = 8.5, 2.5, 6.4, 11.0, -2.0, -11.6
    plate([(ax-w, t), (ax+w, t), (ax+w, n), (ax+head, n), (ax, b), (ax-head, n), (ax-w, n)], -5, 2.4, red, None,
          .75 if not small else .5, segments=1, line=.7)


def crew(small):
    # Colours follow the three coats of the big tab; the boss stands in front.
    skin = ink('#e6ba8c', .7, glow=.5)
    if small:
        cast_list = [((-7.0, 8, -1.0), 3.2, 5, '#46566a', '#93281a', '#e2cb8c', '#3d2018', '#d8d2c0'),
                     ((7.0, 8, -1.4), 3.2, -5, '#efe4c8', '#2f5c3e', '#d9c48d', '#a5281b', '#efe4c8'),
                     ((0, -8, 2.2), 4.2, 0, '#b5633a', '#26364a', '#ead69d', '#a5281b', '#f4ead0')]
    else:
        cast_list = [((-10.4, 9, -1.0), 4.5, 6, '#46566a', '#93281a', '#e2cb8c', '#3d2018', '#d8d2c0'),
                     ((10.4, 9, -1.6), 4.5, -6, '#efe4c8', '#2f5c3e', '#d9c48d', '#a5281b', '#efe4c8'),
                     ((0, -9, 3.2), 5.9, 0, '#b5633a', '#26364a', '#ead69d', '#a5281b', '#f4ead0')]
    for at, s, turn, coat, felt, band, tie, shirt in cast_list:
        root = seat(at, s, (8, 0, turn*3))
        man(root, ink(coat, .8, glow=.25), ink(felt, .8), ink(band, .8), skin, shirt, tie, hat=(-2, 0, 0),
            lift=.08, fine=not small, eyes='#e6ba8c')


def pay(small):
    gold = foil((.02, '#753c05'), (.30, '#b4691a'), (.52, '#f2a01c'), (.66, '#f4b040'), (.90, '#fbe9b4'))
    if small:
        dollar(0, .5, 5.0, 5.9, 1.9, gold, y=-2.2, chamfer=.6, line=.6, reach=8.8/5.9, bar=lit_gold(), bar_width=2)
    else:
        dollar(0, 0, 7.0, 7.9, 2.7, gold, reach=12/7.9, bar=lit_gold(), bar_width=2)


def plus(small, minus=False):
    brass = foil((.0, '#4a3012'), (.28, '#8a6430'), (.55, '#c9a25c'), (.80, '#ead69d'), (.95, '#fff3cd'))
    wood = ink('#96281a', .35)
    if small:
        cx, cz, r, ring = -2, 2, 6.0, .95
        arm, thick = 3, 1
    else:
        cx, cz, r, ring = -2.5, 2.5, 8.3, 1.25
        arm, thick = 4.5, 1.5
    n = 64
    glass = ink('#d5e6df', .2, glow=.55)
    disc = [(cx+r*cos(2*pi*i/n), cz+r*sin(2*pi*i/n)) for i in range(n)]
    plate(disc, 0, .5, glass, None, 0, line=0)
    # handle first, so the bezel overlaps its ferrule
    d = Vector((1, 0, -1)).normalized()
    c = Vector((cx, 0, cz))
    a, b, e = (r+.6, r+3.0, r+9.2) if not small else (r+.4, r+1.9, r+7.2)
    fat = 1.75 if not small else 1.45
    cord([c+d*(a+(b-a)*i/4) for i in range(5)], fat*.82, brass, line=.5)
    cord([c+d*(b+(e-b)*i/12) for i in range(13)], lambda t: fat*(.92+.28*sin(pi*min(1, t*1.05))), wood, line=.5)
    cord([(cx+r*cos(2*pi*i/n), -.8, cz+r*sin(2*pi*i/n)) for i in range(n)], ring, brass, closed=True, line=.8)
    if not small:
        glint = ink('#fffaf0', .3, glow=.9)
        cord([(cx+(r-2.1)*cos(t), -.4, cz+(r-2.1)*sin(t)) for t in [radians(115+5*i) for i in range(11)]],
             lambda t: .1+.45*sin(pi*t), glint, line=0)
    dark = ink('#15202e', .6, glow=.4)
    prof = [(-thick, arm), (thick, arm), (thick, thick), (arm, thick), (arm, -thick), (thick, -thick), (thick, -arm),
            (-thick, -arm), (-thick, -thick), (-arm, -thick), (-arm, thick), (-thick, thick)]
    if minus:
        prof = [(-arm, -thick), (arm, -thick), (arm, thick), (-arm, thick)]
    plate([(cx+x, cz+z) for x, z in prof], -1.2, .5, dark, None, 0, line=0)


# --- studio ----------------------------------------------------------------

def studio():
    """Warm key high on the left, a weak cool return on the right, cream walls."""
    global scene, coll
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    coll = scene.collection
    scene.render.engine = 'CYCLES'
    cycles = scene.cycles
    cycles.device, cycles.seed, cycles.samples = 'CPU', 0, 48
    cycles.use_denoising = cycles.use_adaptive_sampling = False
    cycles.max_bounces, cycles.transparent_max_bounces = 3, 24
    scene.render.film_transparent = True
    scene.render.image_settings.file_format, scene.render.image_settings.color_mode = 'PNG', 'RGBA'
    scene.render.resolution_x = scene.render.resolution_y = SIDE
    scene.render.dither_intensity = 0
    scene.view_settings.view_transform, scene.view_settings.look = 'Standard', 'None'
    for power, tint, angle, way in ((3.3, (1, .93, .80), 14, (-.72, -1.05, .9)), (.5, (.66, .82, 1), 40, (1, -.7, .1))):
        sun = bpy.data.lights.new('Sun', 'SUN')
        sun.energy, sun.color, sun.angle = power, tint, radians(angle)
        lamp = bpy.data.objects.new('Sun', sun)
        lamp.rotation_euler = Vector(way).to_track_quat('Z', 'Y').to_euler()
        coll.objects.link(lamp)
    world = scene.world = bpy.data.worlds.new('Room')
    world.use_nodes = True
    tree = world.node_tree
    link = tree.links.new
    spot, dot, ramp = (tree.nodes.new(n) for n in ('ShaderNodeTexCoord', 'ShaderNodeVectorMath', 'ShaderNodeValToRGB'))
    dot.operation = 'DOT_PRODUCT'
    dot.inputs[1].default_value = Vector((-.55, -.35, .76)).normalized()*.5
    link(spot.outputs['Generated'], dot.inputs[0])
    half = tree.nodes.new('ShaderNodeMath')
    half.operation = 'ADD'
    half.inputs[1].default_value = .5
    link(dot.outputs['Value'], half.inputs[0])
    link(half.outputs[0], ramp.inputs['Fac'])
    stops = ramp.color_ramp.elements
    stops[0].position, stops[0].color = .22, (.035, .028, .035, 1)
    stops[1].position, stops[1].color = .93, (1, .93, .78, 1)
    mid = stops.new(.58)
    mid.color = (.24, .21, .20, 1)
    back = tree.nodes['Background']
    link(ramp.outputs['Color'], back.inputs['Color'])
    back.inputs['Strength'].default_value = .85
    camera = bpy.data.cameras.new('Camera')
    camera.type, camera.clip_end = 'ORTHO', 400
    eye = bpy.data.objects.new('Camera', camera)
    eye.location, eye.rotation_euler = (0, -150, 0), (pi/2, 0, 0)
    coll.objects.link(eye)
    scene.camera = eye


BUILDERS = {fn.__name__: fn for fn in (boot, fallen, crew, ladder, pay, plus)}


def main(folder, names):
    folder.mkdir(parents=True, exist_ok=True)
    for name in names or BUILDERS:
        for cut, width in CANVAS.items():
            inks.clear()
            studio()
            scene.camera.data.ortho_scale = width
            BUILDERS[name](cut == 'small')
            scene.render.filepath = str(folder/f'key-{name}-{cut}.png')
            bpy.ops.render.render(write_still=True)


if __name__ == '__main__':
    target, *subjects = sys.argv[sys.argv.index('--')+1:]
    main(Path(target).resolve(), subjects)
