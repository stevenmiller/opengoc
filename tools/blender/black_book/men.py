# SPDX-License-Identifier: GPL-3.0-or-later
"""Hard men in good coats, for the Little Black Book's sketches: metres, facing -y, feet at the origin."""
from math import cos, pi, radians, sin, tau

import bmesh
import bpy
from mathutils import Matrix, Vector, noise

from book_kit import COUNT, add, group, paint


def egg(b, size, at, turn=(0, 0, 0)):
    m = Matrix.Translation(at)
    for a, axis in zip(turn, 'XYZ'):
        m = m @ Matrix.Rotation(a, 4, axis)
    bmesh.ops.create_uvsphere(b, u_segments=28, v_segments=18, radius=1, matrix=m @ Matrix.Diagonal((*size, 1)))


def limb(b, points, n=24):
    """A round limb through (place, radius) pairs, its ends closed."""
    rings = []
    ps = [Vector(p) for p, _ in points]
    for i, (p, (_, r)) in enumerate(zip(ps, points)):
        way = (ps[min(i+1, len(ps)-1)]-ps[max(i-1, 0)]).normalized()
        q = way.to_track_quat('Z', 'Y')
        rings.append([b.verts.new(p+q @ Vector((r*cos(tau*k/n), r*sin(tau*k/n), 0))) for k in range(n)])
    for a, c in zip(rings, rings[1:]):
        for k in range(n):
            b.faces.new((a[k], a[(k+1) % n], c[(k+1) % n], c[k]))
    b.faces.new(rings[0][::-1])
    b.faces.new(rings[-1])


def trunk(b, stations, n=56, square=2.5):
    """A body through (height, half width, half depth, forward) stations."""
    rings = []
    for z, w, d, f in stations:
        ring = []
        for k in range(n):
            c, s = cos(tau*k/n), sin(tau*k/n)
            ring.append(b.verts.new((w*abs(c)**(2/square)*(1 if c > 0 else -1), -f+d*abs(s)**(2/square)*(1 if s > 0 else -1), z)))
        rings.append(ring)
    for a, c in zip(rings, rings[1:]):
        for k in range(n):
            b.faces.new((a[k], a[(k+1) % n], c[(k+1) % n], c[k]))
    b.faces.new(rings[0][::-1])
    b.faces.new(rings[-1])


def smooth(points, steps=6):
    """Stations or places eased into a curve."""
    out = []
    for i in range(len(points)-1):
        p = [points[max(0, i-1)], points[i], points[i+1], points[min(len(points)-1, i+2)]]
        for k in range(steps):
            t = k/steps
            out.append(tuple(.5*(2*b+(c-a)*t+(2*a-5*b+4*c-d)*t*t+(3*b-a-3*c+d)*t**3) for a, b, c, d in zip(*p)))
    return out+[tuple(points[-1])]


def melt(b, mat, voxel, rounds, parent, own=True, bend=None):
    """Everything in b becomes one skin, eased; bend(place, normal) moves it."""
    raw = bpy.data.meshes.new('Raw')
    bmesh.ops.recalc_face_normals(b, faces=b.faces)
    b.to_mesh(raw)
    b.free()
    o = bpy.data.objects.new('Raw', raw)
    bpy.context.scene.collection.objects.link(o)
    m = o.modifiers.new('One skin', 'REMESH')
    m.mode, m.voxel_size, m.use_smooth_shade = 'VOXEL', voxel, True
    e = o.modifiers.new('Ease', 'SMOOTH')
    e.factor, e.iterations = .5, rounds
    mesh = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    bpy.data.objects.remove(o)
    if bend:
        moved = [v.co+bend(v.co, v.normal) for v in mesh.vertices]
        for v, p in zip(mesh.vertices, moved):
            v.co = p
        mesh.update()
    mesh.materials.clear()
    return add(mesh, mat, parent=parent, smooth=True, own=own)


def patch(coat, outline, mat, parent, lift, thick, own=False, step=.012):
    """A flat piece of cloth (x, z) laid on the front of the coat."""
    b = bmesh.new()
    face = b.faces.new([b.verts.new((x, 0, z)) for x, z in outline])
    lo, hi = (Vector((f(x for x, _ in outline), 0, f(z for _, z in outline))) for f in (min, max))
    for axis, no in ((0, (1, 0, 0)), (2, (0, 0, 1))):
        k = 1
        while lo[axis]+k*step < hi[axis]:
            at = Vector((0, 0, 0))
            at[axis] = lo[axis]+k*step
            bmesh.ops.bisect_plane(b, geom=b.verts[:]+b.edges[:]+b.faces[:], plane_co=at, plane_no=no)
            k += 1
    for v in b.verts:
        hit, p, normal, _ = coat.ray_cast(Vector((v.co.x, -1, v.co.z)), Vector((0, 1, 0)))
        if hit:
            v.co.y = p.y-lift
    mesh = bpy.data.meshes.new('Cloth')
    b.to_mesh(mesh)
    b.free()
    o = add(mesh, mat, parent=parent, smooth=True, own=own)
    m = o.modifiers.new('Thick', 'SOLIDIFY')
    m.thickness, m.offset = thick, 0
    return o


def mirror(outline):
    return [(-x, z) for x, z in outline[::-1]]


def head(skin, parent, jaw=1., nose=1., heavy=0.):
    b = bmesh.new()
    egg(b, (.077, .098, .098), (0, .012, 1.705))
    egg(b, (.066+heavy*.010, .078, .070), (0, -.016, 1.640))
    egg(b, (.050*jaw+heavy*.012, .058, .042), (0, -.030, 1.603))
    egg(b, (.024*jaw, .020, .018), (0, -.082, 1.585))
    egg(b, (.054, .018, .011), (0, -.086, 1.690))                 # the brow
    for s in (-1, 1):
        egg(b, (.022, .020, .015), (s*.044, -.070, 1.650), (0, s*.3, 0))
        egg(b, (.0165, .012, .011), (s*.031, -.080, 1.669))           # eyelids
        egg(b, (.008, .021, .033), (s*(.077+heavy*.004), .012, 1.655), (-.15, 0, s*.25))
        egg(b, (.012*nose, .012, .008), (s*.010*nose, -.103, 1.631))
    limb(b, [((0, -.088, 1.688), .008), ((0, -.106, 1.655), .010*nose), ((0, -.117-.004*nose, 1.637), .012*nose), ((0, -.100, 1.628), .009)])
    egg(b, (.025, .012, .0055), (0, -.090, 1.6135))
    egg(b, (.021, .012, .0065), (0, -.088, 1.6025))
    limb(b, [((0, .022, 1.44), .068+heavy*.012), ((0, .012, 1.53), .060+heavy*.012), ((0, .008, 1.62), .058+heavy*.01)])
    return melt(b, skin, .0036, 5, parent)


def hat(felt, band, parent, tilt=(0, 0), brim=.066):
    """A snap-brim fedora: pinched crown, the brim down over the eyes."""
    g = group((0, .008, 1.722), (tilt[0], tilt[1], 0), parent)
    n = 72
    COUNT[0] += 1

    def rings(stations, mat):
        v, f = [], []
        for w, d, z in stations:
            for k in range(n):
                c, s = cos(tau*k/n), sin(tau*k/n)
                x, y, h = w*c, d*s, z(c, s) if callable(z) else z
                v.append((x, y, h))
        for j in range(len(stations)-1):
            f += [(j*n+k, j*n+(k+1) % n, (j+1)*n+(k+1) % n, (j+1)*n+k) for k in range(n)]
        mesh = bpy.data.meshes.new('Felt')
        mesh.from_pydata(v, [], f)
        return add(mesh, mat, parent=g, smooth=True, own=False)

    # the brim curls up at the sides and back and snaps down in front
    curl = lambda t: lambda c, s: t*t*(.030*c*c+(.020*s if s > 0 else -.034*s*s))
    brimmed = rings([(.083+brim*t, .104+brim*1.02*t, curl(t)) for t in (0, .2, .4, .6, .8, 1)], felt)
    m = brimmed.modifiers.new('Thick', 'SOLIDIFY')
    m.thickness = .004
    # the crown, dented along the top and pinched in front
    crown = []
    for t in (0, .15, .3, .45, .6, .72, .82, .90, .96, 1):
        crown.append((.083-.012*t-.016*max(0, t-.7)/.3, .104-.012*t-.018*max(0, t-.7)/.3, .112*t))
    for t in (.85, .6, .3, .02):
        w, d = .055*t, .074*t
        crown.append((w, d, .116))
    top = rings(crown, felt)
    for v in top.data.vertices:
        front = max(0, -v.co.y/.1)**2*max(0, v.co.z/.112)**1.5
        side = max(0, 1-abs(abs(v.co.x)-.045)/.035)
        v.co.x *= 1-.34*front*(1 if abs(v.co.x) > .008 else 0)
        v.co.z += .006*front
        v.co.y += .010*front*side
        v.co.z -= .026*2.718**(-(v.co.x/.024)**2)*max(0, (v.co.z-.075)/.04)
    rings([(.0852, .1062, .001), (.0845, .1055, .013), (.0832, .1040, .031), (.082, .103, .0312)], band)
    return g


def hand(skin, parent, at, turn, curl=.6, side=1):
    """A relaxed or gripping hand, fingers towards -z, its back towards -y."""
    g = group(at, turn, parent)
    b = bmesh.new()
    egg(b, (.040, .017, .050), (0, 0, -.045))
    limb(b, [((0, 0, .03), .027), ((0, 0, -.02), .029)])
    for i, long in enumerate((.070, .080, .074, .058)):
        x = (-.029+.0195*i)*side
        p, a = Vector((x, 0, -.080)), 0
        pts = [(tuple(p), .0100)]
        for part in (.42, .32, .26):
            a += curl
            p = p+Vector((0, sin(a), -cos(a)))*long*part
            pts.append((tuple(p), .0092))
        limb(b, pts, 12)
    limb(b, [((-.030*side, .004, -.030), .013), ((-.050*side, .018, -.058), .0115), ((-.046*side, .034, -.084), .010)], 12)
    return melt(b, skin, .0035, 4, g)


def man(at, turn=0., cloth=.05, felt=.06, skin=.36, tall=1., wide=1., arms=(None, None), tie=.12, look=(0, 0), tilt=(.10, .04), jaw=1.,
        nose=1., heavy=0., scarf=False, seed=1.):
    """arms: for the left and right, the elbow and the wrist, or None to hang."""
    g = group(at, (0, 0, turn))
    g.scale = (tall*wide, tall*(1+(wide-1)*.8), tall)
    wool = paint(f'Wool {cloth}', cloth, .95)
    fold = paint(f'Lapel {cloth}', cloth*1.7, .8)
    white, silk = paint('Shirt', .84, .8), paint(f'Silk {tie}', tie, .35)
    flesh = paint(f'Skin {skin}', skin, .55)
    b = bmesh.new()
    trunk(b, smooth([(.42, .285, .200, -.01), (.70, .255, .185, 0), (.98, .222+heavy*.03, .160+heavy*.05, .01+heavy*.02), (1.10, .214+heavy*.03, .150+heavy*.05, .014+heavy*.02),
                     (1.26, .232, .150+heavy*.02, .018), (1.37, .248, .138, .010), (1.425, .240, .112, -.002), (1.462, .170, .092, -.010), (1.490, .100, .078, -.014), (1.510, .078, .070, -.016)]))
    ends = []
    for s, bent in zip((-1, 1), arms):
        elbow, wrist = bent or ((.292, .035, 1.150), (.285, -.035, .900))
        place = lambda p: (s*p[0], p[1], p[2])
        mid = lambda p, q, t: tuple(x+(y-x)*t for x, y in zip(p, q))
        top = (.150, .004, 1.375)
        limb(b, [(place(p), r) for p, r in ((top, .060), ((.212, .006, 1.352), .078), ((.238, .008, 1.310), .080), (mid((.238, .008, 1.310), elbow, .5), .074), (elbow, .066), (mid(elbow, wrist, .5), .060), (wrist, .054))])
        ends.append((place(elbow), place(wrist)))
    elbows = [Vector(e) for e, _ in ends]

    def drape(p, no):
        v = Vector((p.x*9+seed*7, p.y*9, p.z*2.2))
        h = noise.noise(v)*.011*min(1, max(.25, (1.45-p.z)*2.2))
        h += noise.noise(Vector((p.x*24+seed, p.y*24, p.z*9)))*.0035
        for e in elbows:                                                    # creases where the arm bends
            near = max(0, 1-(p-e).length/.16)
            h += near*.010*sin((p.z+p.x*.7+p.y*.5)*95+3*noise.noise(p*11))
        if abs(p.x) < .2 and p.y < 0:                                         # drawn towards the button
            pull = max(0, 1-abs(p.z-1.10)/.22)*max(0, 1-abs(p.x)/.2)
            h += .005*pull*sin((p.z-1.10)*70*(1 if p.z > 1.1 else -1)+abs(p.x)*40)
        return no*h

    coat = melt(b, wool, .009, 6, g, bend=drape)
    bpy.context.view_layer.update()
    # what shows between the lapels, then the lapels, the edge of the front and its buttons
    COUNT[0] += 1
    patch(coat, [(0, 1.200), (.070, 1.44), (.062, 1.488), (-.062, 1.488), (-.070, 1.44)], white, g, .001, .002)
    COUNT[0] += 1
    patch(coat, [(-.012, 1.462), (.012, 1.462), (.021, 1.30), (0, 1.20), (-.021, 1.30)], silk, g, .007, .010)
    patch(coat, [(-.017, 1.488), (.017, 1.488), (.012, 1.458), (-.012, 1.458)], silk, g, .012, .018)
    COUNT[0] += 1
    lapel = [(.002, 1.170), (.056, 1.462), (.074, 1.488), (.112, 1.440), (.098, 1.408), (.142, 1.392), (.104, 1.285)]
    patch(coat, lapel, fold, g, .008, .006)
    COUNT[0] += 1
    patch(coat, mirror(lapel), fold, g, .009, .006)
    COUNT[0] += 1
    patch(coat, [(-.004, 1.175), (.008, 1.175), (.030, .50), (.018, .50)], fold, g, .003, .005)
    horn = paint('Horn', .03, .3)
    for x, z in ((-.055, 1.13), (.070, 1.13), (-.052, 1.00), (.078, 1.00), (-.05, .87), (.086, .87)):
        hit, p, no, _ = coat.ray_cast(Vector((x, -1, z)), Vector((0, 1, 0)))
        if hit:
            b = bmesh.new()
            bmesh.ops.create_cone(b, cap_ends=True, segments=20, radius1=.0125, radius2=.011, depth=.006)
            mesh = bpy.data.meshes.new('Button')
            b.to_mesh(mesh)
            b.free()
            add(mesh, horn, p+no*.003, no.to_track_quat('Z', 'Y').to_euler(), g)
    # a stiff collar, and the coat's own round the neck
    for mat, r, lo, hi, front in ((white, .068, 1.492, 1.532, .02), (wool, .084, 1.468, 1.520, .05)):
        v, f = [], []
        n = 40
        for j, z in enumerate((lo, hi)):
            for k in range(n+1):
                a = -pi/2+front*8+(tau-front*16)*k/n
                v.append((r*(1-.06*j)*cos(a), .010+r*1.08*(1-.06*j)*sin(a), z+(.012*sin(a) if j else .010*sin(a))))
        f = [(k, k+1, n+2+k, n+1+k) for k in range(n)]
        mesh = bpy.data.meshes.new('Collar')
        mesh.from_pydata(v, [], f)
        o = add(mesh, mat, parent=g, smooth=True)
        m = o.modifiers.new('Thick', 'SOLIDIFY')
        m.thickness = .008
    top = group((0, 0, 0), (0, 0, 0), g)
    pivot = Vector((0, .01, 1.52))
    top.location, top.rotation_euler = pivot, (look[0], 0, look[1])
    top.scale = (1.10, 1.10, 1.10)
    inner = group(-pivot+Vector((0, 0, -.040)), (0, 0, 0), top)
    head(flesh, inner, jaw, nose, heavy)
    hat(paint(f'Felt {felt}', felt, .9), paint('Ribbon', .015, .4), inner, tilt)
    return g, ends, flesh
