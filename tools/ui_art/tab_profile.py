# SPDX-License-Identifier: GPL-3.0-or-later
"""A man's head sculpted for the side view, with his felt hat. Blender 5.2.

The card portraits are modelled for a lens in front: turned sideways they show a flat
cheek and no angle to the jaw. This head starts from the outline of a face in profile.
Units: chin 0, crown 100, and x runs forward from the ear (or backward when `way` is
-1). The near side of the head is at negative y.
"""
from math import cos, pi, sin

import bpy
import numpy as np

import key_models as kit
from key_models import ball, cord, curve, fuse, ink, loft, mesh, plate

# The outline without the nose, from the crown over the brow and chin to the nape.
OUTLINE = ((0, 100), (15, 98.5), (27, 94), (35.5, 85), (40, 75), (42.2, 67.5), (43.6, 63), (42.2, 59), (40.6, 55), (41.4, 48),
           (42.6, 40), (43.8, 33.5), (43.8, 30), (42.8, 25), (41.6, 21.4), (40, 18.8), (41, 15.6), (40, 12), (36, 9.8),
           (28.5, 9.4), (20.5, 11), (11, 15.4), (2, 21), (-3.5, 27.5), (-7.5, 34.5), (-10, 40), (-17, 41), (-28, 39), (-38, 43), (-45, 52),
           (-48.5, 65), (-46.5, 78), (-38, 90), (-21, 98))
HUB = 4, 50


def outline():
    path = np.array([(p.x, p.y) for p in curve(OUTLINE, 14, closed=True)])
    return np.vstack([path, path[:1]])


class Skull:
    """Depth of the near half of the head over its side view, as a function of (x, z)."""
    def __init__(self, build):
        self.path = outline()
        self.build = build                       # broad (+) or lean (-) face
        turn = np.arctan2(self.path[:-1, 1]-HUB[1], self.path[:-1, 0]-HUB[0])
        order = np.argsort(turn)
        self.turn, self.reach = turn[order], np.hypot(self.path[:-1, 0]-HUB[0], self.path[:-1, 1]-HUB[1])[order]

    def edge(self, angle):
        return np.interp(angle, self.turn, self.reach, period=2*pi)

    def depth(self, x, z):
        x, z = np.broadcast_arrays(np.asarray(x, float), np.asarray(z, float))
        flat = np.stack([x.ravel(), z.ravel()], 1)
        a, b = self.path[:-1], self.path[1:]
        way = b-a
        near = np.empty(len(flat))
        for i in range(0, len(flat), 2000):
            p = flat[i:i+2000, None]
            t = np.clip(((p-a)*way).sum(-1)/((way**2).sum(-1)+1e-9), 0, 1)
            near[i:i+2000] = np.sqrt((((p-a-t[..., None]*way)**2).sum(-1)).min(1))
        near = near.reshape(x.shape)
        inside = np.hypot(x-HUB[0], z-HUB[1]) <= self.edge(np.arctan2(z-HUB[1], x-HUB[0]))+1e-6
        wide = np.interp(z, (0, 8, 20, 34, 47, 60, 76, 100), (15, 18, 25.5, 30.5, 34, 36, 38, 38))
        wide = wide+self.build*np.interp(z, (0, 20, 45, 60), (2, 3, 1.5, 0))
        turn = np.interp(x, (-50, -15, 12, 45), (36, 34, 30, 20))
        # The jaw is an edge, not a slope: its cheek plane runs almost to the rim.
        turn = turn*np.where(x > -14, np.interp(z, (0, 12, 26, 44), (.62, .58, .74, 1)), 1)
        s = np.clip(near/turn, 0, 1)
        d = wide*np.sqrt(np.maximum(0, 1-(1-s)**2))

        def form(cx, cz, w, h, lean=0.):
            u, v = x-cx, z-cz
            u, v = u*cos(lean)+v*sin(lean), -u*sin(lean)+v*cos(lean)
            return np.exp(-(u/w)**2-(v/h)**2)
        d = d-6.6*form(35, 56, 6.5, 4.6)+2.6*form(36, 64.5, 9, 3, -.18)              # orbit, brow ridge
        d = d+3.6*form(22, 48.5, 13, 4.6, .16)-2.2*form(20, 31, 11, 8, -.35)         # cheekbone, hollow cheek
        d = d+1.8*form(0, 30, 8, 8)-2.4*form(25, 69, 10, 8)                         # jaw muscle, temple
        d = d-.9*form(37.5, 30, 2.4, 9, .42)+.7*form(40, 27, 6, 7)                 # fold beside the mouth, muzzle
        d = d-1.3*form(33, 50.5, 5, 1.3, -.25)+.4*form(36, 15, 5, 4)                 # under the eye, chin
        return np.where(inside, np.maximum(d, 0), 0)*np.clip(near/.5, 0, 1)

    def shell(self, way, material, root):
        """Both halves in one closed skin, dense where the surface turns away."""
        n, m = 260, 70
        angle = np.linspace(-pi, pi, n, endpoint=False)
        t = np.sin(np.linspace(0, 1, m+1)[1:]*pi/2)
        r = self.edge(angle)
        x, z = HUB[0]+np.outer(t, r*np.cos(angle)), HUB[1]+np.outer(t, r*np.sin(angle))
        d = self.depth(x, z)
        d[-1] = 0
        points, hub = [], float(self.depth(HUB[0], HUB[1]))
        for side in (-1, 1):
            points += [(way*HUB[0], side*hub, HUB[1])]
            points += [(way*a, side*b, c) for a, b, c in zip(x.ravel(), d.ravel(), z.ravel())]
        faces, half = [], 1+n*m
        for base in (0, half):
            faces += [(base, base+1+i, base+1+(i+1) % n) for i in range(n)]
            faces += [(base+1+j*n+i, base+1+j*n+(i+1) % n, base+1+(j+1)*n+(i+1) % n, base+1+(j+1)*n+i)
                      for j in range(m-1) for i in range(n)]
        faces += [(1+(m-1)*n+i, 1+(m-1)*n+(i+1) % n, half+1+(m-1)*n+(i+1) % n, half+1+(m-1)*n+i) for i in range(n)]
        return mesh(points, faces, material, root, smooth=True, line=0)


def nodes(material):
    tree = material.node_tree
    return tree, tree.nodes.new, tree.links.new, tree.nodes['Principled BSDF']


def grain(material, size, height, stretch=(1, 1, 1), mottle=0.):
    """Fine relief, and if wanted an uneven dye: pores, felt, wool or combed hair."""
    tree, add, link, shader = nodes(material)
    spot, scale, noise, bump = (add('ShaderNodeTexCoord'), add('ShaderNodeMapping'), add('ShaderNodeTexNoise'),
                                add('ShaderNodeBump'))
    scale.inputs[3].default_value = tuple(v/size for v in stretch)
    noise.inputs['Scale'].default_value, noise.inputs['Detail'].default_value = 1, 3
    bump.inputs['Strength'].default_value, bump.inputs['Distance'].default_value = 1, height
    link(spot.outputs['Object'], scale.inputs[0])
    link(scale.outputs[0], noise.inputs['Vector'])
    link(noise.outputs['Fac'], bump.inputs['Height'])
    link(bump.outputs['Normal'], shader.inputs['Normal'])
    if mottle:
        base = shader.inputs['Base Color'].default_value[:3]
        ramp = add('ShaderNodeValToRGB')
        for mark, at, k in zip(ramp.color_ramp.elements, (.3, .7), (1-mottle, 1+mottle)):
            mark.position, mark.color = at, (*(min(1, v*k) for v in base), 1)
        link(noise.outputs['Fac'], ramp.inputs['Fac'])
        link(ramp.outputs[0], shader.inputs['Base Color'])


def stain(material, colour, spots, way):
    """Soft oval tints over a base colour: ((x, z), (half-width, half-height), factor, strength)."""
    tree, add, link, shader = nodes(material)
    spot = add('ShaderNodeTexCoord')
    before, base = None, np.array(kit.linear(colour))
    for (x, z), (w, h), tint, strength in spots:
        near, size, ramp, blend = (add('ShaderNodeMapping'), add('ShaderNodeVectorMath'), add('ShaderNodeMapRange'),
                                   add('ShaderNodeMix'))
        near.inputs[1].default_value = (-way*x/w, 0, -z/h)
        near.inputs[3].default_value = (1/w, 0, 1/h)
        size.operation, ramp.interpolation_type, blend.data_type = 'LENGTH', 'SMOOTHSTEP', 'RGBA'
        ramp.inputs['From Min'].default_value, ramp.inputs['From Max'].default_value = 1.15, .35
        ramp.inputs['To Max'].default_value = strength
        link(spot.outputs['Object'], near.inputs[0])
        link(near.outputs[0], size.inputs[0])
        link(size.outputs['Value'], ramp.inputs['Value'])
        link(ramp.outputs[0], blend.inputs[0])
        if before is None:
            blend.inputs[6].default_value = (*base, 1)
        else:
            link(before, blend.inputs[6])
        blend.inputs[7].default_value = (*np.minimum(base*tint, 1), 1)
        before = blend.outputs[2]
    link(before, shader.inputs['Base Color'])


def flesh(colour, way, beard):
    """Skin with blood near the surface: ruddy nose and cheek, shaved jaw, shaded orbit."""
    material = ink(colour, .55)
    tree, add, link, shader = nodes(material)
    shader.inputs['Specular IOR Level'].default_value = .28
    shader.inputs['Subsurface Weight'].default_value = .07
    shader.inputs['Subsurface Radius'].default_value = (3.2, 1.2, .7)
    shader.inputs['Subsurface Scale'].default_value = 1
    stain(material, colour, (
            ((25, 13), (34, 20), (.50, .47, .50), beard), ((2, 24), (18, 20), (.58, .53, .54), beard*.7),
            ((44, 25), (8, 4), (.84, .52, .50), .6), ((54, 39), (9, 9), (1.0, .70, .62), .5),
            ((24, 44), (17, 11), (1.0, .74, .66), .45), ((35, 57), (10, 7.5), (.60, .42, .40), .6),
            ((10, 80), (60, 13), (.80, .70, .66), .4), ((-16, 2), (24, 24), (.58, .44, .40), .9)), way)
    grain(material, 1.5, .07)
    return material


def ear(root, way, side, colour):
    """Rolled helix, inner fold, hollow, tragus and lobe, tilted back and standing off the head."""
    skin = ink(colour, .55)
    skin.node_tree.nodes['Principled BSDF'].inputs['Subsurface Weight'].default_value = .2
    skin.node_tree.nodes['Principled BSDF'].inputs['Subsurface Radius'].default_value = (3, 1, .6)

    def at(a, b, lift):
        a, b = a*cos(.2)-b*sin(.2), a*sin(.2)+b*cos(.2)
        return way*(-6+a), -(side+lift-.42*a), 50+b
    helix = [at(*p) for p in ((.8, .6, 1), (4, 3.4, 1.6), (5, 7.2, 2.2), (2.2, 10.9, 3), (-3, 11.2, 3.6), (-6.8, 7.4, 4), (-7.4, 1.4, 3.8),
                              (-5.6, -4.4, 3), (-2.6, -8.6, 2.2), (.4, -10.6, 1.6), (2.8, -8.8, 1.2), (3.4, -5.4, .8))]
    inner = [at(*p) for p in ((1.6, 7.6, 1.6), (-2.4, 6.6, 2.6), (-4, 2, 3), (-3, -3, 2.6), (.4, -5.2, 1.8), (2.6, -4, 1.4))]
    parts = [cord(curve(helix, 8), lambda t: 1.25+.75*max(0, t-.6)/.4+.2*sin(pi*t), skin, line=0),
             cord(curve(inner, 8), 1.05, skin, line=0), ball(at(3.9, -1.6, 1.4), (1.5, 1.3, 2.1), skin, line=0),
             ball(at(.2, -8, 1.2), (2.7, 1.3, 2.7), skin, line=0), ball(at(-1.6, 1, -.6), (6, 1.9, 9.4), skin, line=0)]
    fuse(parts, .3, skin, root, line=0, soften=3)
    ball(at(.9, -.6, 1.2), (2.3, .8, 3.3), ink('#4a2018', .9), root, line=0)


def hair(root, way, skull, colour):
    """Barbered sides below the hat: a sideburn, and a taper from behind the ear to the nape."""
    dark = ink(colour, .5)
    grain(dark, 1.4, .4, (1, 1, .2), .3)

    def patch(levels, front, back):
        rows = np.linspace(levels[0], levels[-1], 34)
        f, b = np.interp(rows, levels, front), np.interp(rows, levels, back)
        u = np.linspace(0, 1, 40)
        x = f[:, None]+(b-f)[:, None]*u
        z = np.repeat(rows[:, None], 40, 1)
        fade = np.minimum(1, (rows-rows[0])/5)[:, None]*np.minimum(1, np.minimum(u*9, 1))
        d = skull.depth(x, z)+(.2+1.1*fade)
        points = [(way*p, -q, r) for p, q, r in zip(x.ravel(), d.ravel(), z.ravel())]
        mesh(points, [(j*40+i, j*40+i+1, (j+1)*40+i+1, (j+1)*40+i) for j in range(33) for i in range(39)], dark, root,
             smooth=True, line=0)
    patch((39, 44, 52, 60, 67, 73), (-29, -24, -18.5, -16.5, -7, 2), (-35, -40, -45.6, -48.4, -49, -48))
    patch((47, 52, 60, 67, 73), (6, 8, 10, 14, 18), (3.6, 3.2, 1.6, -7, -4))


def felt(root, way, colour, band, bow):
    """A snap-brim hat with a creased crown. The brim dips over the eyes and lifts behind."""
    cloth, silk = ink(colour, .95), ink(band, .5)
    grain(cloth, 1.1, .12, mottle=.12)
    shader = cloth.node_tree.nodes['Principled BSDF']
    shader.inputs['Specular IOR Level'].default_value = .12
    shader.inputs['Sheen Weight'].default_value = .25
    n = 128

    def rings(spec, shape, material, close=True, **kw):
        points = [shape(rx*cos(t), ry*sin(t), z) for z, rx, ry in spec for t in (2*pi*i/n for i in range(n))]
        faces = [(j*n+i, j*n+(i+1) % n, (j+1)*n+(i+1) % n, (j+1)*n+i) for j in range(len(spec)-1) for i in range(n)]
        if close:
            faces.append(tuple(range((len(spec)-1)*n, len(spec)*n)))
        return mesh([(way*(x-2), y, z) for x, y, z in points], faces, material, root, smooth=True, line=0)

    def crown(x, y, z):
        top = z
        high = max(0, min(1, (z-88)/20))
        pinch = np.exp(-((x-27)/12)**2)*high
        z += high*(3.4*x/40-3.2*np.exp(-((x+4)/17)**2)+1.2*np.exp(-((x-27)/9)**2))
        return x-1.5*high*(x > 0), y*(1-.34*pinch), z+.5*sin(x*.23)*high-.24*max(0, top-78)
    body = [(70, 46.4, 39.4), (76, 46.1, 39), (84, 45.4, 38), (92, 44.3, 36.6), (99, 42.8, 34.4), (104.5, 40.4, 31.4),
            (108.4, 36.8, 27), (110.6, 32, 21), (111, 27.5, 15), (108.6, 24, 9), (106, 20, 4), (105, 12, 1)]
    rings(body, crown, cloth)

    def drape(x, y, z):
        out = max(0, np.hypot(x/46, y/39)-1)/.6
        ahead = x/(np.hypot(x, y)+1e-6)
        return x, y, z+out**1.5*(-9.5*max(0, ahead)**1.4+8.5*max(0, -ahead)**1.2+3.2*(1-ahead*ahead))+.4*sin(y*.12+x*.05)*out
    spans = np.linspace(0, 1, 12)
    leaf = [(71.4, 45+27*s, 38+24.5*s) for s in spans]+[(70, 45+27*s, 38+24.5*s) for s in spans[::-1]]
    rings(leaf, drape, cloth, False)
    lip = [drape(72*cos(t), 62.5*sin(t), 70.7) for t in (2*pi*i/n for i in range(n))]
    cord([(way*(x-2), y, z) for x, y, z in lip], .95, cloth, root, closed=True, line=0)
    ribbon = [(71.6, 47.2, 40.2), (72, 47.3, 40.3), (80, 46.8, 39.8), (88.4, 46, 38.7), (88.8, 45.2, 37.8)]
    rings(ribbon, crown, silk, False)
    if bow:
        for x0, x1 in ((-14, -5.4), (-4.6, 3)):
            plate([(way*x0, 73), (way*x1, 74.6), (way*x1, 83), (way*x0, 84.6)], -41.6, 1.2, silk, root, .4, line=0)
        plate([(way*-5.8, 73.4), (way*-4, 73.4), (way*-4, 84.4), (way*-5.8, 84.4)], -42.6, 1.6, silk, root, .4, line=0)


def head(root, way, skin, locks, hat=None, band=None, *, build=0., beard=.5, bow=False, nose=1., smile=0.):
    skull = Skull(build)
    tone = flesh(skin, way, beard)
    parts = [skull.shell(way, tone, None)]
    # Nose: a narrow bridge opening into the bulb and wing, with the septum tucked under.
    ridge = ((61, 42.4, 2.4), (57.5, 41.6, 2.6), (53, 44.6, 3.1), (48.5, 48.4, 3.7), (44, 52, 4.4), (40.5, 54.8, 5.2),
             (38, 55.8, 5.6), (36, 55, 5.2), (34.4, 51.6, 4), (33.4, 47, 2.6))
    lift = lambda f: 41+(f-41)*nose
    parts.append(loft([(z, way*36, 0, lift(f)-36, w) for z, f, w in reversed(ridge)], tone, line=0, square=1.1))
    for side in (-1, 1):
        parts.append(ball((way*(lift(48.4)), side*5.3, 37.6), (4.4, 2.9, 3.5), tone, line=0))
        # Lips meet at the front and draw back round the teeth.
        for rows in (((44.4, .5, 27.2), (43.2, 6, 27), (40, 11, 26.3+smile*.4), (36.4, 14.4, 25.3+smile)),
                     ((43.4, .5, 23.1), (42.2, 6, 23.1), (39.6, 10.8, 23.6+smile*.4), (36.6, 14.2, 24.7+smile))):
            parts.append(cord(curve([(way*x, side*y, z) for x, y, z in rows], 6), lambda t: 1.5-1.*t, tone, line=0))
        parts.append(cord(curve([(way*x, side*y, z) for x, y, z in ((-18, 16.4, 46), (-15, 16.4, 22), (-11, 13.6, 2), (-7, 7, -20))], 6),
                          3., tone, line=0))
    # The neck leans: it leaves the shoulders well behind the ear and climbs forward to the jaw.
    # A full throat: it meets the jaw well forward, so no bare gap opens under the chin.
    neck = [(-36, -27, 0, 24, 23), (-18, -21, 0, 21, 20), (-4, -17, 0, 19.5, 18), (6, -14, 0, 19.5, 17.5),
            (15, -11.5, 0, 18.5, 17.5), (34, -17, 0, 19.5, 19.5), (52, -18, 0, 14, 16)]
    parts.append(loft([(z, way*x, y, a, b) for z, x, y, a, b in neck], tone, line=0))
    fuse(parts, .55, tone, root, line=0, soften=5)
    # Eye: a wet ball behind two lids; from the side only a wedge of it shows.
    eye = way*31.2, -15.6, 55.8
    ball(eye, (7.3, 6.9, 7.1), ink('#b8ab9b', .25), root, line=0)
    ball((way*36.6, -19.4, 56), (1.9, 1.9, 2.9), ink('#2c1d16', .15), root, line=0)
    lid = ink(skin, .55)
    for lo, hi, size in ((1.6, 9, 1.13), (-9, -2.5, 1.08)):
        rows, cols = 12, 40
        points = []
        for j in range(rows):
            up = (lo+(hi-lo)*j/(rows-1))/9
            up = max(-1, min(1, up))
            for i in range(cols):
                t = 2*pi*i/cols
                r = (1-up*up)**.5
                points.append((eye[0]+7.3*size*r*cos(t), eye[1]+6.9*size*r*sin(t), eye[2]+7.1*size*up-.05*7.3*r*cos(t)*way))
        mesh(points, [(j*cols+i, j*cols+(i+1) % cols, (j+1)*cols+(i+1) % cols, (j+1)*cols+i)
                      for j in range(rows-1) for i in range(cols)], lid, root, smooth=True, line=0)
    lash = [(eye[0]+way*8.2*cos(t), eye[1]-7.8*sin(t), 57.4-.5*cos(t)) for t in (i*pi/20 for i in range(-1, 12))]
    cord(lash, .42, ink('#2a1712', .8), root, line=0)
    dark = ink(locks, .7)
    for i in range(16):
        t = i/15
        x, z = 42.5-15.5*t, 62.4+2.2*sin(pi*min(1, t*1.25))-1.8*t*t
        y = float(skull.depth(x, z))
        x2, z2 = x-4.4, z+.7-1.6*t
        cord([(way*x, -y-.5, z-.6), (way*(x-2), -float(skull.depth(x-2, z+.6))-.9, z+.5),
              (way*x2, -float(skull.depth(x2, z2))-.5, z2)], lambda s: .7-.45*s, dark, root, line=0, n=6)
    # The seam of the mouth and the nostril.
    seam = [(44.8, 1, 25.1), (43.4, 7, 25), (40, 12, 24.8+smile*.4), (35, 16.6, 24.4+smile*1.2)]
    cord(curve([(way*x, -y, z) for x, y, z in seam], 6), lambda t: .75-.35*t, ink('#4c1f1a', .9), root, line=0)
    ball((way*lift(50.4), -6.4, 35.4), (1.9, 1.3, 1.), ink('#32140f', .9), root, line=0)
    ear(root, way, float(skull.depth(-5, 50)), skin)
    hair(root, way, skull, locks)
    if hat:
        felt(root, way, hat, band, bow)
