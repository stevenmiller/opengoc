# SPDX-License-Identifier: GPL-3.0-or-later
"""Summer trees. Render with vehicles/render.py -- OUT --trees-only."""
from math import cos, sin, tau
from random import Random

import bpy

import furniture
import layout


# Crown outline from the lowest sprays to the leader, then width, height,
# drift of the leader and a foliage tint. Each level is a whorl of boughs.
PROFILES = {
    'linden': ((.84, 1, .92, .77, .57, .32), .94, 1, -.10, (.122, .193, .039)),
    'plane': ((.63, .92, 1, .95, .82, .54), 1, .91, .12, (.078, .149, .047)),
    'oval': ((.62, .89, 1, .94, .77, .42), .79, 1.03, .04, (.097, .185, .060)),
    'vase': ((.47, .75, .93, 1, .94, .64), .98, .97, -.16, (.112, .166, .040)),
}
# The two kerb trees are different shapes: 4 is a broad dome, widest low down, and 30 a round head on a
# clear stem. Neither tapers to a point. Outline, width, height, drift and tint, as above.
KERB = {
    4: {'linden': ((.90, 1, .98, .87, .71, .50), 1, 1, -.06, (.150, .176, .036)),
        'plane': ((.80, .97, 1, .92, .77, .56), .98, .94, .08, (.112, .146, .042)),
        'oval': ((.76, .94, 1, .93, .77, .53), .90, 1.02, .03, (.128, .166, .048)),
        'vase': ((.68, .88, 1, .99, .84, .60), .96, .97, -.10, (.142, .158, .038))},
    30: {'linden': ((.70, .95, 1, .97, .86, .63), 1, 1, -.05, (.140, .172, .040)),
         'plane': ((.62, .91, 1, .99, .88, .66), 1.02, .95, .08, (.108, .142, .044)),
         'oval': ((.66, .92, 1, .95, .82, .58), .92, 1.03, .03, (.122, .162, .050)),
         'vase': ((.56, .83, .98, 1, .91, .68), .98, .98, -.10, (.138, .154, .040))},
}


def trunk(rig, radius, base, drift, bark, park):
    pipe = rig.piping
    thick = .135 if park else .088
    if not park:
        # Soil inside a flush iron rim. The guard is four thin pickets close to the
        # stem, held by two bands: it must not read as a black block under the tree.
        rig.prop_cylinder((0, 0, .018), .37, .036, rig.cast_iron)
        rig.prop_cylinder((0, 0, .038), .32, .024, rig.bark)
        for i in range(4):
            a = (i+.5)*tau/4
            pipe([(.165*cos(a), .165*sin(a), z) for z in (.04, .62)], .017, rig.zinc)
        for z in (.18, .56):
            pipe([(.17*cos(i*tau/16), .17*sin(i*tau/16), z) for i in range(17)], .017, rig.cast_iron)
    pipe([(0, 0, 0), (.02, 0, .85), (-.02, .02, base*.77),
          (drift*radius*.4, 0, base+.82)], thick, bark)
    for i in range(4):
        a = i*tau/4 + drift
        pipe([(.18*cos(a), .18*sin(a), .06), (0, 0, .42)], thick*.57, bark)
        pipe([(0, 0, base*(.69+i*.05)), (.24*radius*cos(a), .24*radius*sin(a), base),
              (.56*radius*cos(a), .56*radius*sin(a), base+.70)], thick*.58, bark)


def spreading(rig, rng, radius, base, top, drift, bark, spray):
    # Long, forked arms carry distinct low islands of leaves, with daylight
    # around the branches. Stagger the higher whorls towards the leader.
    rig.piping([(0, 0, .05), (0, 0, base), (drift, -.12, top-.85)], .15, bark)
    for level, (count, reach, height) in enumerate(((4, .76, .21), (5, .70, .53), (5, .33, .85))):
        for i in range(count):
            a = tau*i/count - layout.yaw(0) + drift + rng.uniform(-.16, .16)
            r = radius*reach*rng.uniform(.88, 1.03)
            x, y = r*cos(a), r*sin(a)
            z = base+(top-base)*height + rng.uniform(-.31, .31)
            rig.piping([(0, 0, z*.53), (x*.43, y*.43, z-.56), (x, y, z)], .088, bark)
            for j in range(6):
                b = tau*j/6
                spray(x+.48*cos(b), y+.48*sin(b), z+rng.uniform(-.20, .20),
                      rng.uniform(.41, .57)+level*.05, rng.choice((0, 1))+level)
    spray(drift, -.12, top-.78, .82, 3)


def crown(rig, rng, profile, radius, base, top, drift, colour, kind, bark):
    # Make the leaf sprays a single mesh. Broad, smooth inner masses take
    # the light; rings of smaller, uneven tufts break up their silhouettes.
    vertices, faces, shades = [], [], []
    park = kind in furniture.PARK_TINTS

    def tuft(x, y, z, r, shade):
        p = len(vertices)
        vertices.extend([(x, y, z+r), (x, y, z-.81*r)])
        a = rng.random()*tau
        for i in range(7):
            a += tau/7
            w = r*rng.uniform(.80, 1.16)
            vertices.append((x+w*cos(a), y+w*sin(a), z+r*rng.uniform(-.35, .30)))
            u, v = p+2+i, p+2+(i+1)%7
            faces.extend(((p, u, v), (p+1, v, u)))
            shades.extend((shade, shade))

    def spray(x, y, z, r, shade):
        tuft(x, y, z, r*.85, shade)
        for j in range(34):
            b, c = j*2.4, rng.uniform(-1.26, 1.26)
            span = r*rng.uniform(.68, .92)
            u, v, w = x+span*cos(b)*cos(c), y+span*sin(b)*cos(c), z+span*sin(c)
            if not park:
                # Kerb crowns end in small loose sprays with daylight between them, thinnest underneath.
                if rng.random() < (.34 if c < -.4 else .14):
                    continue
                far = rng.uniform(1, 1.24)
                u, v, w = x+(u-x)*far, y+(v-y)*far, z+(w-z)*far
            tuft(u, v, w, r*(rng.uniform(.20, .31) if park else rng.uniform(.13, .25)), shade)
            for _ in range(4 if park else 5):
                tuft(u+rng.uniform(-.36, .36)*r, v+rng.uniform(-.36, .36)*r,
                     w+rng.uniform(-.36, .36)*r, r*rng.uniform(.08, .16), shade)

    if kind == 40:
        spreading(rig, rng, radius, base, top, drift, bark, spray)
        profile = ()
    for level, width in enumerate(profile):
        t = level/(len(profile)-1)
        n = max(3, round(9*width))
        r = min(.44*radius, (top-base)*.17)
        # Wide whorls need an inner ring too, not a smooth cap.
        inner = n//2 if radius > 3*r else 0
        for i in range(n + inner + 1):
            a = tau*i/n + 2.4*level + rng.uniform(-.17, .17)
            reach = max(0, radius*width - r*.97)*rng.uniform(.86, 1.07)
            if i >= n:
                reach *= .5 if i < n+inner else 0
                a += i*tau/n
            x, y = reach*cos(a)+t*drift*radius, reach*sin(a)
            z = base+r+(top-base-2*r)*t+r*rng.uniform(-.25, .24)
            shade = rng.choice((0, 1, 1, 2)) + int(t > .55)
            tuft(x*.60, y*.60, z, r*.90, shade)
            if not park and not level:
                # Let light into the lowest whorl, or it prints as one dark clump.
                shade = min(3, shade + (i % 3 == 0))
            spray(x, y, z, r, shade)
    mesh = bpy.data.meshes.new('Summer foliage')
    mesh.from_pydata(vertices, [], faces)
    for factor in ((.40, .68, .98, 1.34) if park else (.61, .84, 1.03, 1.24)):
        mat = rig.paint('Leaf', tuple(c*factor for c in colour), 0, 1)
        shader = mat.node_tree.nodes.get('Principled BSDF')
        shader.inputs['IOR'].default_value = 1.08
        # Cool bounce inside the park crowns; keep the street light intact.
        shader.inputs['Emission Color'].default_value = (.035, .07, .09, 1) if park else (*colour, 1)
        shader.inputs['Emission Strength'].default_value = .046 if park else .13
        mesh.materials.append(mat)
    for face, shade in zip(mesh.polygons, shades):
        face.material_index = shade
        face.use_smooth = True
    obj = bpy.data.objects.new('Summer crown', mesh)
    bpy.context.collection.objects.link(obj)
    obj.parent = rig.chassis


def render(output, rig):
    scene = rig.scene
    w, h = furniture.RENDER
    scene.render.resolution_x, scene.render.resolution_y = 3*w, 3*h
    scene.camera.data.ortho_scale = w/layout.SCALE
    rise = layout.GROUND - layout.HEIGHT/2
    bark = rig.paint('Pale bark', (.48, .39, .26), 0, .92)
    # A pale reflected light under the canopy keeps the thin trunk legible.
    shader = bark.node_tree.nodes.get('Principled BSDF')
    shader.inputs['Emission Color'].default_value = (.57, .49, .35, 1)
    shader.inputs['Emission Strength'].default_value = .26
    # Lift the softbox over the park trees too; avoid a burnt spot on the
    # side of the larger crowns as they approach the key light.
    for lamp in (o for o in scene.objects if o.type == 'LIGHT'):
        lamp.location.z += 4
        lamp.data.size = 6
        lamp.rotation_euler = (-lamp.location).to_track_quat('-Z', 'Y').to_euler()
    park_bark = rig.paint('Weathered bark', (.17, .12, .08), 0, .95)
    # Only park trees get the low, warm rim light. Hide it on the kerb.
    bpy.ops.object.light_add(type='AREA', location=(-5, 2, 10))
    sun = bpy.context.object
    sun.data.energy, sun.data.size, sun.data.color = 2300, 3.5, (1, .79, .48)
    sun.rotation_euler = (-sun.location).to_track_quat('-Z', 'Y').to_euler()
    for kind, (views, spread, base, tip) in furniture.TREES.items():
        park = kind in furniture.PARK_TINTS
        sun.hide_render = not park
        x, y = furniture.tree_foot(kind)
        scene.camera.data.shift_x = (w/2-x)/w
        scene.camera.data.shift_y = (y-h/2-rise)/w
        for index, form in enumerate(furniture.FORMS):
            name = f'{kind}-{form}'
            rig.chassis = bpy.data.objects.new(name, None)
            bpy.context.collection.objects.link(rig.chassis)
            profile, width, height, drift, colour = KERB.get(kind, PROFILES)[form]
            if park:
                tint = furniture.PARK_TINTS[kind][index]
                colour = {'copper': (.252, .075, .020), 'rust': (.200, .052, .016),
                          'green': (.076, .136, .033)}[tint]
                if kind == 40:
                    colour = tuple(c*.65 for c in colour)
            wood = park_bark if park else bark
            trunk(rig, spread, base, drift, wood, park)
            crown(rig, Random(kind*100+index), profile, spread*width, base, tip*height, drift, colour, kind, wood)
            for d in range(views):
                rig.chassis.rotation_euler.z = layout.yaw(d * layout.DIRECTIONS // views)
                path = output / layout.filename(name, d)
                scene.render.filepath = str(path)
                bpy.ops.render.render(write_still=True)
                rig.remove_stamps(path)
            for obj in list(rig.chassis.children) + [rig.chassis]:
                bpy.data.objects.remove(obj, do_unlink=True)
