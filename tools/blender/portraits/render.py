# SPDX-License-Identifier: GPL-3.0-or-later
"""Original studio busts. Blender 5.x -b --factory-startup -t 2 --python-exit-code 1 -P render.py -- OUT [sheet ...]

Front elevation: z is height above the bottom of the photograph, +y is
away from the lens. Shoot whole heads, not floating eyes: the sculpt casts
shadows into its own sockets. Each take uses the same sitter and camera.
"""
import shutil
import sys
from functools import lru_cache
from math import cos, exp, pi, sin, sqrt, tau
from pathlib import Path

if __package__:
    # The mixed studio also imports the vehicle rig, which has its own layout.
    from . import bust, cast, layout, studio, tailor, wardrobe
    from .classic import GOLD, HAIR, INK, shade, sitting
else:
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    from classic import GOLD, HAIR, INK, shade, sitting
    import bust
    import cast
    import layout
    import studio
    import tailor
    import wardrobe


@lru_cache(None)
def paint(colour):
    import bpy
    material = bpy.data.materials.new(colour)
    material.use_nodes = True
    shader = material.node_tree.nodes.get('Principled BSDF')
    # Hair is brushed, not polished: a broad glint would print as a grey stripe across a dark head.
    hair, eye = colour.startswith('hair:'), colour.startswith('eye:')
    rgb = tuple((x / 255) ** 2.2 for x in bytes.fromhex(colour.split(':')[-1]))
    shader.inputs['Base Color'].default_value = (*rgb, 1)
    shader.inputs['Roughness'].default_value = .62 if hair else .58
    shader.inputs['Specular IOR Level'].default_value = .2 if hair else .19
    if eye:
        # The white of an eye sits in the shade of the brow. A little of its own
        # light keeps it from printing as part of the socket at 64 pixels.
        shader.inputs['Emission Color'].default_value = (*rgb, 1)
        shader.inputs['Emission Strength'].default_value = .2
    return material


class Model:
    """Assemble disconnected lofts, tubing and folded cloth in one smooth mesh."""
    def __init__(self):
        self.vertices, self.faces, self.inks = [], [], []
        self.materials = {}

    def patch(self, rows, colour, closed=False):
        start = len(self.vertices)
        width = len(rows[0])
        for row in rows:
            self.vertices.extend(row)
        for j in range(len(rows) - 1):
            for i in range(width if closed else width - 1):
                a = start + width * j
                b, c = a + i, a + (i + 1) % width
                self.faces.append((b, c, c + width, b + width))
                self.inks.append(self.materials.setdefault(colour, len(self.materials)))

    def loft(self, colour, rings, deform=None, n=36):
        rows = []
        for z, w, d, y in rings:
            row = []
            for i in range(n):
                t = tau * i / n
                x, depth = w * sin(t), y - d * cos(t)
                row.append(deform(x, depth, z, t) if deform else (x, depth, z))
            rows.append(row)
        self.patch(rows, colour, True)

    def bead(self, colour, x, y, z, w, d, h):
        rings = [(z + h * sin(t), w * cos(t), d * cos(t), y)
                 for t in (pi * (i / 10 - .5) for i in range(11))]
        self.loft(colour, rings, lambda a, b, c, t: (x + a, b, c), 16)

    def cord(self, colour, points, radius):
        from mathutils import Vector
        rows = []
        for i, point in enumerate(points):
            delta = Vector(points[min(i + 1, len(points) - 1)]) - Vector(points[max(0, i - 1)])
            a = delta.cross(Vector((0, 1, 0))).normalized()
            b = delta.normalized().cross(a)
            r = radius[i] if isinstance(radius, list) else radius
            rows.append([Vector(point) + r * (a * cos(t) + b * sin(t)) for t in (k * tau / 8 for k in range(8))])
        self.patch(rows, colour, True)

    def fit(self, woman):
        for i, (x, y, z) in enumerate(self.vertices):
            x, z = layout.fit(woman, x, z)
            self.vertices[i] = x, y, z

    def place(self, x):
        import bpy
        mesh = bpy.data.meshes.new('Sitting')
        mesh.from_pydata(self.vertices, [], self.faces)
        for colour in self.materials:
            mesh.materials.append(paint(colour))
        mesh.polygons.foreach_set('material_index', self.inks)
        mesh.polygons.foreach_set('use_smooth', [True] * len(self.faces))
        obj = bpy.data.objects.new('Bust', mesh)
        obj.location.x = x
        bpy.context.scene.collection.objects.link(obj)
        return obj


# The mixed book miniatures and study A still need the earlier sculpt.
def sculpt(m, skin, woman, age, shape, broad):
    """One continuous surface, including the nose. Return the front depth
    so lids, lips and brows can follow the contours instead of floating.
    """
    jaw = (12.9, 15.1, 14, 15.8, 13.4)[shape] - 1.2*woman
    cheek = (15.8, 17.1, 16.6, 17.4, 16.2)[shape]
    chin = (20, 21, 20.4, 22, 21.6)[shape]
    # Height, half-width, depth radius, centre of section. Shorter steps
    # where the jaw rolls into the under-chin and the temples turn in.
    profile = [(chin, .3, 1, -10), (chin+.5, 4.7-woman, 5, -8), (chin+2, jaw*(.58-.10*woman), 10, -3.7),
               (26, jaw*(.85-.12*woman), 13, -1), (30, jaw, 14, 0), (38, cheek-.8, 16, 1),
               (44, cheek, 17, 2), (50, 16, 18, 2.5), (56, 16.5, 18, 2),
               (61, 16, 17, 1.5), (66, 14.3, 15, 2), (70, 10, 11, 2),
               (72, 5, 6, 2), (72.6, .1, .1, 2)]

    def section(z):
        for a, b in zip(profile, profile[1:]):
            if z <= b[0]:
                t = (z-a[0]) / (b[0]-a[0])
                return tuple(u + t*(v-u) for u, v in zip(a[1:], b[1:]))
        return profile[-1][1:]

    wing = 2.48 + .65*broad - .22*woman

    def relief(x, z):
        u = abs(x)
        def form(cx, cz, w, h):
            return exp(-((u-cx)/w)**2 - ((z-cz)/h)**2)
        # Lower orbital rim, recessed socket and broad brow ridge.
        y = 2*form(7.2, 47.5, 4.7, 2.8) - (1.95-.55*woman)*form(6.7, 51.5, 5.3, 2.2)
        y -= 1.75*form(10, 42.6, 4.8, 3.9) + .67*form(7.4, 45.3, 3.8, 1.35)
        y += (.4 + .21*shape)*form(11, 36, 3.8, 4.3)
        # Bridge into bulb, lateral wings and the groove below the septum.
        y -= (4.1-.5*woman)*form(0, 44, 2.15, 7) + 3.8*form(0, 39, 2.15+.6*broad, 2.2)
        y -= 2.65*form(wing, 38.4, 1.46, 1.6) - .65*form(0, 36.4, 2.7, .77)
        # The muzzle, lower lip sulcus and rounded mental pad.
        y -= 1.24*form(0, 33, 6.8, 3.7) + 1.75*form(0, chin+3.7, 5.5, 3.3)
        y += .65*form(0, 28.8, 4, 1.25) + .58*form(6, 31.8, .85, 1.2)
        y += (.36 + age)*form(6+(35-z)*.43, 35, 1, 5)
        if age:
            y += .96*form(7, 44, 3.5, .85)
        return y

    def plane(x, y, z, angle):
        return x, y + relief(x, z) if cos(angle) > 0 else y, z

    def front(x, z, lift=0):
        w, d, y = section(z)
        return x, y - d*sqrt(max(0, 1-(x/w)**2)) + relief(x, z) - lift, z

    rings = []
    for a, b in zip(profile, profile[1:]):
        for i in range(9):
            z = a[0] + (b[0]-a[0])*i/9
            rings.append((z, *section(z)))
    m.loft(skin, rings + profile[-1:], plane, 128)
    # Flare the neck into the shoulders, then taper to the collar opening.
    if woman:
        collar = [(6, .1, 1, 0), (8, 7, 7, 0), (12, 12.6, 9, 0),
                  (15, 10, 9, 0), (19, 9, 10, 1), (33, 11, 10, 2)]
    else:
        collar = [(15, .1, 1, 0), (16, 7, 6, 0), (19, 11.3, 9, 1),
                  (23, 10.8, 10, 1), (35, 11.6, 10, 2)]
    m.loft(shade(skin, .89), collar)
    for side in (-1, 1):
        m.cord(shade(skin, .4), [front(side*(wing + t*.79), 37.55 + .18*t, .12)
                                 for t in (-1, 0, 1)], [.14, .42, .1])
        # Pinched lobe and folded helix, tilted back toward the temple.
        ear = [(40, .5, 1, 0), (41, 1.5, 1.6, 0), (47, 2.5, 2.6, 0),
               (51, 2.4, 2, 0), (52.4, 1.7, 1, 0), (53, .2, .1, 0)]
        m.loft(shade(skin, .92), ear, lambda x,y,z,t: (x + side*(16.6 + .12*(z-46)), y, z))
        m.cord(shade(skin, .67), [(side*17, -2, 43), (side*18, -2.6, 48),
                                  (side*18.5, -2, 51), (side*16.8, -2, 51)], [.12, .56, .36, .16])
        if woman:
            m.bead(GOLD, side*16.2, -3, 40.6, .98, 1, 1.4)
    if age:
        for z in (56, 58.5):
            m.cord(shade(skin, .86), [front(x, z + .01*x*x, .04) for x in range(-8, 9)], .13)
    return front


def eyes(m, k, woman, hair, skin, front):
    arch = (.72, 1.15, .6, 1.35, 1, 1.3)[k] + woman*.53
    opening = (1.29, 1.42, 1.04, 1.5, 1.21, 1.33)[k] + .15*woman
    iris = ('442b22', '485b63', '5a3422', '596538', '42251a', '42362a')[k]
    for s in (-1, 1):
        x = s*7.25
        z = 47.4 + .13*s
        upper, lower, brow, crease = [], [], [], []
        for i in range(21):
            t = i/20
            u = 2*t-1
            bulge = 1-u*u
            a = x + s*3.48*u
            centre = z + .22*u
            upper.append(front(a, centre + opening*bulge, .17))
            lower.append(front(a, centre - .78*opening*bulge, .17))
            crease.append(front(a, centre + 1.5*opening*bulge + .7, .08))
            brow.append(front(s*(3.1+9.8*t), 50.9 + arch*sin(t*pi) + (k%3-1)*.88*u + .22*s, .13))
        # A narrow almond aperture and tapered lids, not an exposed oval globe.
        m.patch([lower, [front(x + s*3.48*(i/10-1), z+.22*(i/10-1), .66) for i in range(21)], upper], 'd5c8bb')
        cx, cy, cz = front(x, z+.08, .74)
        m.bead(iris, cx, cy, cz, 1.45, .53, opening)
        m.bead(INK, cx, cy-.47, cz, .98, .19, opening*.86)
        m.bead('f9eee3', cx-.48, cy-.68, cz+.28, .35, .19, .32)
        taper = [max(.09, sin(i*pi/20)**.6) for i in range(21)]
        m.cord(shade(skin, .76), crease, [.21*t for t in taper])
        m.cord(shade(skin, .84), lower, [.26*t for t in taper])
        m.cord(INK if woman else '40281f', upper, [(.48 if woman else .42)*t for t in taper])
        m.cord(shade(hair, .74), brow, [(.61 if woman else .83)*(1-(i/21)**2) for i in range(21)])
        if k >= 4:
            rim = [(x + 5.45*cos(t), -19.2, z + (4.3 if k == 4 else 3.4)*sin(t))
                   for t in (i*tau/36 for i in range(37))]
            m.cord('775037' if k == 4 else INK, rim, .39 if k == 4 else .56)
            m.cord(INK, [(s*12.6, -19, z+.6), (s*16, -8, z+1.6)], .37)
    if k >= 4:
        m.cord(INK, [(-2, -19, 47.5), (0, -20, 48.3), (2, -19, 47.5)], .44)


def mouth(m, k, woman, hair, skin, front):
    red = ('952235', 'b03036', '7f1725', 'a32444')[k] if woman else shade(skin, .76)
    width = 5.95 + .42*(k % 2)
    for s in (-1, 1):
        seam, upper, lower = [], [], []
        for j in range(13):
            t = j / 12
            x = s*width*t
            z = 31.9 + (1.04, -.65, .28, -.43)[k]*t*t + .22*s*t
            upper.append(front(x, z + (.45 + .32*sin(t*tau))*(1-t*t), .46))
            lower.append(front(x, z - .61*(1-t*t), .53))
            seam.append(front(x, z, .87))
        radii = [(.78 if woman else .53)*(1 - (j/13)**2) for j in range(13)]
        m.cord(red, upper, radii)
        m.cord(shade(red, 1.18), lower, radii)
        m.cord('502928', seam, .24)
        m.bead(shade(skin, .63), *seam[-1], .37, .23, .48)


def coiffure(m, k, woman, colour):
    """A side part, widow's peak, fringe or brushed back waves."""
    def part(x, y, z, t):
        back = (1-cos(t))*.5
        drop = (9 + 10*woman)*back + (3, -1, 0, -3)[k]*sin(t) + 4*abs(sin(t))
        if k == 1:
            drop += 3*exp(-(x/3)**2)
        lift = (0, 1, .3, 1.5)[k]
        return x, y, z + lift - drop*max(0, (74-z)/10)
    m.loft(colour, [(62, 17.3, 19.3, 2), (65, 17.5, 19.7, 2), (69, 16.9, 18.4, 2),
                    (72, 13.8, 15, 2), (74, 6, 8, 2), (74.4, .1, .1, 2)], part)
    for side in (-1, 1):
        if woman:
            # The side falls start inside the crown; curl out below the brim.
            length = (18, 32, 26, 14)[k]
            rings = [(length, .4, 2, 0), (length+1, 4.2, 5, 0), (length+5, 5.8, 7, 0),
                     (42, 6.2, 9, 0), (50, 5.2, 10, 0), (60, 4.2, 9, 0),
                     (66, 3.3, 6, 0), (69, .1, .1, 0)]
            def curl(x, y, z, t):
                centre = 16.6 + 1.15*sin(z*.38+k) - .28*max(0,z-53) - .18*max(0,33-z)
                return x + side*centre, y + sin(t*7+z*.32)*.53, z
            m.loft(colour, rings, curl, 48)
        else:
            m.bead(colour, side*15.9, -3, 55, 1.33, 5, 6)
    for j in range(9):
        x = -10 + j*2.5
        direction = 1 if k % 2 else -1
        wave = []
        for i in range(11):
            t = i/10
            u = x + direction*(1 if k == 2 else 3)*sin(t*pi/2)
            z = 62 + 8*t - x*direction*.1 - (2 if k == 2 else 0)
            wave.append((u, -17.8 + u*u*.035 + 13*t**3, z))
        m.cord(shade(colour, 1.09), wave, [.12, .55, .8, .9, .84, .83, .75, .63, .5, .28, .1])


def legacy_sitting(m, number, take):
    woman = layout.female(number)
    age = number % 5 == 2 or number % 11 == 5
    skin = layout.complexion(number)
    hair = ('afa599', '655e5b', '84817a', '56483f')[take % 4] if age else HAIR[(number + take % 4) % len(HAIR)]
    front = sculpt(m, skin, woman, age, number % 5, take % 2)
    eyes(m, take, woman, hair, skin, front)
    mouth(m, take % 4, woman, hair, skin, front)
    coiffure(m, take % 4, woman, hair)
    # Flatten the top of the pomade and skull together, above the cut.
    # The brow, temples and crown fitting must stay at the same height.
    m.vertices = [(x, y, z - .14*max(0, z-58)) for x, y, z in m.vertices]
    m.fit(woman)


def jail_bars():
    """A keyed foreground for the organiser cards. No backdrop or sitter."""
    m = Model()
    rods = (-31, -13, 13, 31)
    for x in rods:
        m.loft('383e45', [(-2, 2.3, 2.3, 0), (82, 2.3, 2.3, 0)],
               lambda u, y, z, t: (x+u, y, z), 24)
        for z in (7, 73):
            m.loft('242832', [(z+h, r, r, 0) for h, r in ((-4, 2.4), (-3.5, 3), (3.5, 3), (4, 2.4))],
                   lambda u, y, z, t: (x+u, y, z), 24)
            m.bead('77766f', x, -5, z, 1.25, .8, 1.25)
    for z in (7, 73):
        # Broad rolled bands sit in front of the rods; the rivets catch the key light.
        m.patch([[(x, y, z+h) for x in (-42, 42)] for y, h in
                 ((-2, -2.8), (-4, -2.8), (-4.7, -2.3), (-4.7, 2.3), (-4, 2.8), (-2, 2.8))], '343942')
    for colour in ('383e45', '343942', '242832', '77766f'):
        shader = paint(colour).node_tree.nodes['Principled BSDF']
        shader.inputs['Metallic'].default_value = .42
        shader.inputs['Roughness'].default_value = .32
    return m


def light(scene):
    """The sitters' own lamps: a hard key high on the lens's right, as the game's portraits have it,
    a weak fill and a rim. The far side of the nose, cheek and hat brim stays in shade."""
    import bpy
    from mathutils import Vector
    scene.cycles.samples = 24
    lamps = [o for o in scene.objects if o.type == 'LIGHT']
    for lamp, (direction, power, softness, colour) in zip(lamps, [
            ((7.5, -6.5, 5.5), 3.3, .3, (1, .965, .92)), ((-5, -9, 1.5), .7, .8, (.93, .96, 1)),
            ((0, -6, -3), .3, .8, (1, .9, .84)), ((-3, 2, 4), 1.3, .4, (1, .97, .92))]):
        lamp.rotation_euler = Vector(direction).to_track_quat('Z', 'Y').to_euler()
        lamp.data.energy, lamp.data.angle, lamp.data.color = power, softness, colour


def shoot(scene, models, path):
    """One strip. A wide coat ends at its own frame instead of showing at the edge of the next one."""
    for m in models:
        m.vertices[:] = [(min(39.95, max(-39.95, x)), y, z) for x, y, z in m.vertices]
    studio.shoot(scene, models, path)


def main():
    output, *only = sys.argv[sys.argv.index('--') + 1:]
    root = Path(output)
    root.mkdir(parents=True, exist_ok=True)
    scene = studio.init()
    # The bars keep the studio's own lamps: they hang over cards lit by the page.
    if not only or 'jail' in only:
        studio.shoot(scene, [jail_bars()], root / 'jail.png')
    light(scene)
    for number in range(layout.FACES):
        name, first = f'face-{number}', cast.lead(number)
        if only and name not in only:
            continue
        shared = root / f'face-{first}.png'
        if number != first and (not only or shared.name[:-4] in only):
            shutil.copyfile(shared, root / f'{name}.png')  # the same person under another ID
            continue
        models = [Model() for _ in range(6)]
        for take, m in enumerate(models):
            bust.sitting(m, cast.SITTERS[number], take, layout.female(number))
            tailor.dress(m, cast.DRESSED.get(number, ()))
        shoot(scene, models, root / f'{name}.png')
    for name in cast.EXTRAS:
        if not only or name in only:
            number = int(name.split('-')[1])
            models = [Model() for _ in range(6)]
            for take, m in enumerate(models):
                bust.sitting(m, cast.sitter(number, 64), take, layout.female(number))
            shoot(scene, models, root / f'{name}.png')
    for name, garments in layout.WEAR.items():
        if not only or name in only:
            models = [Model() for _ in garments]
            for m, garment in zip(models, garments):
                tailor.make(m, garment)
            shoot(scene, models, root / f'{name}.png')


if __name__ == '__main__':
    main()
