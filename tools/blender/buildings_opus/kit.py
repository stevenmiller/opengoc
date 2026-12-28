# SPDX-License-Identifier: GPL-3.0-or-later
"""Mesh and paint helpers for the second set of street buildings.

Units are the street kit's: one unit along a wall is one screen pixel across, one unit of
height one screen pixel up. `u` runs along the left-hand front, `v` along the right-hand side,
and the corner nearest the camera is (96, 0).
"""
from math import cos, sin, tau

import bpy

from buildings.render import RISE, SCALE

SIDE = 96

# Linear RGB. Two brick tones, then the joint.
MASONRY = {
    'brick_red': ((.60, .048, .026), (.230, .016, .010), (.40, .25, .20)),
    'brick_cherry': ((.78, .060, .032), (.38, .022, .013), (.58, .36, .28)),
    'brick_oxblood': ((.34, .030, .020), (.110, .011, .009), (.22, .13, .10)),
    'brick_orange': ((.80, .150, .060), (.40, .052, .024), (.62, .40, .28)),
    'brick_buff': ((.76, .455, .190), (.42, .205, .078), (.62, .44, .26)),
    'brick_brown': ((.40, .070, .036), (.140, .022, .014), (.34, .22, .16)),
    'brick_tan': ((.46, .185, .105), (.25, .092, .055), (.36, .215, .145)),
    'brick_cream': ((.95, .83, .62), (.66, .50, .310), (.52, .41, .28)),
}
ASHLAR = {
    'ashlar_lime': ((.86, .71, .47), (.70, .56, .36), (.37, .28, .18)),
    'ashlar_grey': ((.52, .495, .43), (.42, .40, .345), (.23, .215, .185)),
    'ashlar_brown': ((.30, .145, .078), (.24, .112, .060), (.115, .054, .031)),
    'granite': ((.36, .335, .30), (.28, .262, .235), (.14, .13, .118)),
}
BOARDS = {'board_white': (.90, .87, .78), 'board_ochre': (.74, .46, .17), 'board_sage': (.34, .44, .28)}
SLATES = {
    'slate': ((.150, .142, .135), (.090, .088, .088), (.022, .022, .024)),
    'slate_blue': ((.112, .132, .148), (.066, .082, .096), (.018, .022, .027)),
    'tile': ((.285, .164, .106), (.185, .096, .062), (.064, .036, .026)),
    'shingle': ((.62, .54, .41), (.33, .275, .195), (.20, .165, .115)),
    'shingle_grey': ((.50, .475, .42), (.265, .245, .21), (.165, .150, .125)),
    'shingle_brown': ((.50, .365, .235), (.27, .18, .105), (.165, .11, .07)),
    'flags': ((.215, .222, .262), (.180, .186, .220), (.118, .122, .148)),
    'copper': ((.086, .138, .076), (.072, .116, .064), (.028, .046, .026)),
}
PLAIN = {
    'limestone': (.72, .625, .465), 'brownstone': (.25, .115, .062), 'brownstone_lit': (.40, .205, .112),
    'terracotta': (.60, .235, .105), 'cream': (.92, .78, .53), 'white': (.96, .92, .82), 'sand': (.72, .52, .29),
    'timber': (.52, .245, .070), 'timber_dark': (.24, .100, .028), 'pilaster': (.47, .44, .375), 'olive': (.165, .130, .055), 'pale_gravel': (.60, .55, .46),
    'shopglass': (.075, .100, .135), 'sheen': (.20, .245, .30), 'blue_light': (.085, .225, .47), 'blue_deep': (.022, .062, .165), 'whitewash': (.90, .87, .80),
    'oak': (.29, .115, .040), 'oak_dark': (.135, .052, .021), 'bottle': (.022, .090, .032), 'oxblood': (.19, .016, .014),
    'rust': (.50, .060, .024), 'canvas': (.80, .60, .33), 'navy': (.030, .045, .062),
    'black': (.036, .031, .028), 'stain': (.26, .205, .14), 'iron': (.040, .033, .028), 'pipe': (.082, .070, .060), 'bronze': (.095, .058, .028), 'verdigris': (.150, .270, .175),
    'zinc': (.40, .385, .355), 'lead': (.150, .143, .133), 'gilt': (.92, .60, .15), 'brass': (.74, .43, .10),
    'paving': (.40, .365, .305), 'curb': (.56, .49, .37), 'gravel': (.27, .24, .195), 'tar': (.085, .078, .070),
    'glass': (.030, .036, .048), 'gloom': (.045, .032, .021), 'lamp': (.80, .43, .12), 'linen': (.84, .74, .55),
    'blind': (.56, .43, .22), 'blind_green': (.075, .135, .065), 'goods_red': (.50, .060, .030), 'goods_blue': (.10, .16, .22),
    'leaf': (.075, .165, .035), 'flower': (.70, .055, .040), 'clay': (.46, .150, .066), 'skylight': (.30, .345, .335),
    'sheet': (.200, .188, .168), 'north_light': (.120, .142, .140),
}


def paint(name):
    """One material by name: masonry, slates and boards get a pattern in wall units."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, link = mat.node_tree.nodes, mat.node_tree.links.new
    shader = nodes['Principled BSDF']
    shader.inputs['Roughness'].default_value = .82
    shader.inputs['Specular IOR Level'].default_value = .15
    base = shader.inputs['Base Color']

    def node(kind, **values):
        n = nodes.new('ShaderNode' + kind)
        for key, value in values.items():
            setattr(n, key, value)
        return n

    def math(op, a, b=None, clamp=False):
        n = node('Math', operation=op, use_clamp=clamp)
        for socket, value in zip(n.inputs, (a, b)):
            if value is None:
                continue
            if isinstance(value, (int, float)):
                socket.default_value = value
            else:
                link(value, socket)
        return n.outputs[0]

    def tint(colour, factor):
        # Multiply a colour by a grey level.
        n = node('VectorMath', operation='SCALE')
        if isinstance(colour, tuple):
            n.inputs[0].default_value = colour
        else:
            link(colour, n.inputs[0])
        link(factor, n.inputs['Scale'])
        return n.outputs[0]

    def noise(scale, low, high, stretch=None):
        source = node('TexCoord').outputs['Object']
        if stretch:
            v = node('VectorMath', operation='MULTIPLY')
            v.inputs[1].default_value = stretch
            link(source, v.inputs[0])
            source = v.outputs[0]
        n = node('TexNoise')
        n.inputs['Scale'].default_value = scale
        n.inputs['Detail'].default_value = 2
        link(source, n.inputs['Vector'])
        r = node('MapRange')
        for i, value in enumerate((.32, .68, low, high)):
            r.inputs[i+1].default_value = value
        link(n.outputs['Fac'], r.inputs[0])
        return r.outputs[0]

    # A roof plane turned from the light: the same shingles, deep and a little cooler.
    shade = name.endswith('_shade')
    name = name.removesuffix('_shade')
    pattern = {**MASONRY, **ASHLAR, **SLATES}.get(name)
    if shade:
        pattern = [(r*.27, g*.28, b*.31) for r, g, b in pattern]
    if pattern:
        size = {'ashlar_lime': (16, 8, .30), 'ashlar_grey': (16, 8, .30), 'ashlar_brown': (16, 8, .30), 'granite': (16, 8, .5)}.get(name)
        if name in SLATES:
            size = (12, 64, .55) if name == 'copper' else (6, 6, .4) if name == 'flags' else (6.5, 3.4, .34) if name[:7] == 'shingle' else (6, 4, .42)
        width, row, joint = size or (6.4, 3.2, .46)
        b = node('TexBrick', offset=.5, squash=1)
        for key, value in {'Color1': pattern[0], 'Color2': pattern[1], 'Mortar': pattern[2]}.items():
            b.inputs[key].default_value = (*value, 1)
        for key, value in {'Scale': 1, 'Mortar Size': joint, 'Mortar Smooth': .1, 'Bias': -.15,
                           'Brick Width': width, 'Row Height': row}.items():
            b.inputs[key].default_value = value
        link(node('TexCoord').outputs['UV'], b.inputs['Vector'])
        out = b.outputs['Color']
        low = .94 if name == 'copper' else .80
        link(tint(tint(out, noise(1.7, low, 1.12)), noise(6, .93, 1.05, (1, 1, .16))), base)
    elif name in BOARDS:
        # Lapped boards every four units: a dark reveal under each lip.
        sep = node('SeparateXYZ')
        link(node('TexCoord').outputs['UV'], sep.inputs[0])
        phase = math('FRACT', math('DIVIDE', sep.outputs['Y'], 4))
        lap = node('ValToRGB')
        ramp = lap.color_ramp.elements
        ramp[0].position, ramp[0].color = .0, (1, 1, 1, 1)
        ramp[1].position, ramp[1].color = .72, (.86, .86, .86, 1)
        dark = lap.color_ramp.elements.new(.78)
        dark.color = (.36, .36, .36, 1)
        link(phase, lap.inputs[0])
        link(tint(tint(BOARDS[name], lap.outputs[0]), noise(2.2, .86, 1.05)), base)
    elif name in ('glass', 'skylight', 'north_light', 'shopglass', 'blue_light', 'blue_deep'):
        # The upper lights catch a little sky; the room behind stays dark.
        shader.inputs['Roughness'].default_value = .45
        link(tint(PLAIN[name], noise(1.6, .70, 1.65)), base)
    elif name == 'pale_gravel':
        link(tint(tint(PLAIN[name], noise(20, .72, 1.18)), noise(1.8, .84, 1.08)), base)
    elif name in ('gravel', 'tar', 'lead', 'zinc', 'sheet', 'paving', 'curb', 'verdigris'):
        link(tint(PLAIN[name], noise(2.4, .74, 1.14)), base)
    elif name in ('limestone', 'pilaster', 'whitewash', 'brownstone', 'brownstone_lit', 'terracotta'):
        link(tint(PLAIN[name], noise(3.2, .86, 1.06)), base)
    else:
        base.default_value = (*PLAIN[name], 1)
        if name == 'lamp':
            shader.inputs['Emission Color'].default_value = (1, .50, .14, 1)
            shader.inputs['Emission Strength'].default_value = .28
    return mat


class Mesh:
    """One module: faces with a paint name and wall-unit texture coordinates."""

    def __init__(self):
        self.points, self.faces, self.inks, self.uvs = [], [], [], []
        self.lift = 0
        # Set for the furniture of a roof seen from the other side of the lot.
        self.turned = False

    def poly(self, ink, points, uvs):
        i = len(self.points)
        for u, v, z in points:
            if self.turned:
                u, v = SIDE-u, SIDE-v
            self.points.append(((u+v-SIDE)/SCALE, (v-u)/SCALE, (z+self.lift)/RISE))
        self.faces.append(tuple(range(i, i+len(points))))
        self.inks.append(ink)
        self.uvs.append(tuple(uvs))

    def block(self, ink, u, v, z, w, d, h, top=None):
        """An upright block; `top` insets the upper face on all four sides."""
        t = top or 0
        a = ((u, v), (u+w, v), (u+w, v+d), (u, v+d))
        b = ((u+t, v+t), (u+w-t, v+t), (u+w-t, v+d-t), (u+t, v+d-t))
        self.loft(ink, a, z, b, z+h)

    def loft(self, ink, a, za, b, zb, cap=True):
        """Join two outlines with the same number of corners."""
        n = len(a)
        run = 0
        for i in range(n):
            j = (i+1) % n
            length = ((a[j][0]-a[i][0])**2 + (a[j][1]-a[i][1])**2)**.5
            # Keep courses in step with the wall when a side is parallel to it.
            start = a[i][0] if a[i][1] == a[j][1] else a[i][1] if a[i][0] == a[j][0] else run
            end = a[j][0] if a[i][1] == a[j][1] else a[j][1] if a[i][0] == a[j][0] else run+length
            self.poly(ink, ((*a[i], za), (*a[j], za), (*b[j], zb), (*b[i], zb)),
                      ((start, za), (end, za), (end, zb), (start, zb)))
            run += length
        if cap:
            self.poly(ink, [(*p, zb) for p in b], b)

    def tube(self, ink, u, v, r0, r1, z0, z1, n=14):
        ring = [(cos(tau*(i+.5)/n), sin(tau*(i+.5)/n)) for i in range(n)]
        self.loft(ink, [(u+r0*c, v+r0*s) for c, s in ring], z0, [(u+r1*c, v+r1*s) for c, s in ring], z1)

    def slope(self, ink, points):
        """A roof plane. The first two points are the eaves; courses run parallel to them."""
        (u0, v0, z0), (u1, v1, z1) = points[:2]
        eave = max(1e-6, ((u1-u0)**2 + (v1-v0)**2)**.5)
        eu, ev = (u1-u0)/eave, (v1-v0)/eave
        uvs = []
        for u, v, z in points:
            along = (u-u0)*eu + (v-v0)*ev
            out = -(u-u0)*ev + (v-v0)*eu
            uvs.append((along, (out**2 + (.82*(z-z0))**2)**.5))
        self.poly(ink, points, uvs)

    def finish(self, name, paints):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.points, [], self.faces)
        slots = {ink: i for i, ink in enumerate(sorted(set(self.inks)))}
        for ink in slots:
            if ink not in paints:
                paints[ink] = paint(ink)
            mesh.materials.append(paints[ink])
        layer = mesh.uv_layers.new(name='Wall')
        for polygon, ink, uvs in zip(mesh.polygons, self.inks, self.uvs):
            polygon.material_index = slots[ink]
            for loop, uv in zip(polygon.loop_indices, uvs):
                layer.data[loop].uv = uv
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj


class Wall:
    """One street face. `a` runs along it, `d` is the projection in front of it."""

    def __init__(self, mesh, side):
        self.mesh, self.side = mesh, side
        self.holes = []

    def at(self, a, d, z):
        return (SIDE+d, a, z) if self.side else (a, -d, z)

    def quad(self, ink, corners, uvs=None):
        self.mesh.poly(ink, [self.at(*c) for c in corners], uvs or [(c[0], c[2]) for c in corners])

    def box(self, ink, a, z, w, h, d, back=0, slant=0):
        """A box on the wall. `slant` drops the front edge (awnings, weathered sills)."""
        b, t = a+w, z+h
        self.quad(ink, ((a, d, z-slant), (b, d, z-slant), (b, d, t-slant), (a, d, t-slant)))
        self.quad(ink, ((a, back, t), (a, d, t-slant), (b, d, t-slant), (b, back, t)), ((a, 0), (a, d-back), (b, d-back), (b, 0)))
        self.quad(ink, ((a, back, z), (b, back, z), (b, d, z-slant), (a, d, z-slant)), ((a, 0), (b, 0), (b, d-back), (a, d-back)))
        for x in (a, b):
            self.quad(ink, ((x, back, z), (x, d, z-slant), (x, d, t-slant), (x, back, t)),
                      ((x, z), (x+d-back, z), (x+d-back, t), (x, t)))

    def shape(self, ink, outline, d, back=0):
        """An extruded flat outline of (a, z) points, for arches, gables and brackets."""
        self.quad(ink, [(a, d, z) for a, z in outline])
        if d != back:
            for (a, z), (b, y) in zip(outline, outline[1:]+outline[:1]):
                self.quad(ink, ((a, back, z), (b, back, y), (b, d, y), (a, d, z)))

    @staticmethod
    def arc(x, z, w, rise, n=10):
        """Points of an arch from left to right, springing at height z."""
        if rise <= 0:
            return [(x, z), (x+w, z)]
        r = (w*w/4 + rise*rise)/(2*rise)
        out = []
        for i in range(n+1):
            a = x + w*i/n
            out.append((a, z + (max(0, r*r - (a-x-w/2)**2))**.5 - (r-rise)))
        return out

    def hole(self, x, z, w, h, rise=0, depth=3, reveal='limestone'):
        self.holes.append((x, z, w, h, rise, depth, reveal))

    def close(self, ink, x0, z0, x1, z1, d=0):
        """The wall surface around its openings, with their reveals."""
        xs = sorted({x0, x1, *(x for h in self.holes for x in (h[0], h[0]+h[2]))})
        for a, b in zip(xs, xs[1:]):
            spans = sorted((h[1], h[1]+h[3]+h[4]) for h in self.holes if h[0] < b and h[0]+h[2] > a)
            z = z0
            for low, high in [*spans, (z1, z1)]:
                if low > z:
                    self.quad(ink, ((a, d, z), (b, d, z), (b, d, low), (a, d, low)))
                z = max(z, high)
        for x, z, w, h, rise, depth, reveal in self.holes:
            arc = self.arc(x, z+h, w, rise)
            top = z+h+rise
            for (a, y), (b, t) in zip(arc, arc[1:]):
                if rise:
                    self.quad(ink, ((a, d, y), (b, d, t), (b, d, top), (a, d, top)))
                self.quad(reveal, ((a, d, y), (b, d, t), (b, d-depth, t), (a, d-depth, y)))
            for a in (x, x+w):
                self.quad(reveal, ((a, d, z), (a, d-depth, z), (a, d-depth, z+h), (a, d, z+h)),
                          ((a, z), (a+depth, z), (a+depth, z+h), (a, z+h)))
            self.quad(reveal, ((x, d, z), (x+w, d, z), (x+w, d-depth, z), (x, d-depth, z)))
        self.holes = []

    def ring(self, inks, x, z, w, rise, thick, d, n=9):
        """Voussoirs over an opening."""
        inner = self.arc(x, z, w, rise, n)
        outer = self.arc(x-thick, z, w+2*thick, rise+thick, n) if rise else [(a, z+thick) for a, _ in inner]
        for i, ((a, b), (c, e)) in enumerate(zip(zip(inner, inner[1:]), zip(outer, outer[1:]))):
            self.shape(inks[i % len(inks)], [a, b, e, c], d)

    def column(self, ink, a, z, h, r, d, base=True):
        """A free-standing shaft with a square base and cap."""
        u, v, _ = self.at(a, d, 0)
        self.mesh.tube(ink, u, v, r, r*.86, z, z+h, 10)
        if base:
            for y, t in ((z, 2), (z+h-2.4, 2.4)):
                self.mesh.block(ink, u-r-.8, v-r-.8, y, 2*r+1.6, 2*r+1.6, t)
