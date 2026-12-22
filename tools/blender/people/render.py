# SPDX-License-Identifier: GPL-3.0-or-later
"""Original jointed street figures. Run in background Blender, with -- <output>."""
import sys
import random
from math import cos, pi, radians, sin
from pathlib import Path
from string import digits

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from people import layout
from vehicles import render as studio


def joint(parent, name, at):
    obj = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(obj)
    obj.parent, obj.location = parent, at
    return obj


def mesh(parent, material, vertices, faces):
    data = bpy.data.meshes.new(material.name)
    data.from_pydata(vertices, [], faces)
    data.materials.append(material)
    obj = bpy.data.objects.new(material.name, data)
    bpy.context.collection.objects.link(obj)
    obj.parent = parent
    return obj


def loft(parent, cloth, at, *rings):
    """Join horizontal ellipses from hem to collar, in local metres."""
    points, faces = [], []
    sides = 12
    for z, depth, width in rings:
        start = len(points)
        for i in range(sides):
            angle = i * 2 * pi / sides
            points.append((at[0] + depth * cos(angle), at[1] + width * sin(angle), at[2] + z))
            if start:
                a, b = start + i, start + (i + 1) % sides
                faces.append((a - sides, b - sides, b, a))
    faces.extend([tuple(reversed(range(sides))), tuple(range(start, start + sides))])
    return mesh(parent, cloth, points, faces)


def oval(parent, material, at, x, y, z):
    return loft(parent, material, at, (-z, x * .42, y * .42), (-z * .4, x, y),
                (z * .4, x, y), (z, x * .42, y * .42))


COLOURS = {'slate': (.055, .065, .095), 'coal': (.012, .012, .019),
           'blue': (.018, .065, .23), 'navy': (.009, .022, .072),
           'camel': (.42, .21, .075), 'tweed': (.095, .15, .10),
           'wine': (.48, .015, .052), 'silk': (.94, .65, .32),
           'linen': (.88, .81, .67), 'felt': (.13, .115, .108),
           'skin': (.89, .40, .195), 'chestnut': (.10, .033, .016),
           # period cloth: dull wool, tweed and dyed cotton
           'umber': (.075, .036, .022), 'bottle': (.014, .06, .03), 'pewter': (.17, .175, .18),
           'oxblood': (.13, .012, .016), 'olive': (.11, .12, .04), 'stone': (.4, .34, .24),
           'rust': (.31, .095, .04), 'charcoal': (.03, .032, .036), 'mustard': (.55, .36, .045),
           'teal': (.015, .17, .17), 'plum': (.14, .03, .17), 'rose': (.62, .20, .22),
           'cream': (.9, .84, .66), 'fawn': (.30, .21, .13), 'sage': (.18, .26, .17),
           'ink': (.014, .02, .12), 'tan': (.5, .32, .16),
           'marine': (.025, .105, .16), 'cadet': (.075, .13, .24), 'steel': (.12, .16, .20),
           'midnight': (.014, .024, .045), 'indigo': (.034, .04, .145), 'smoke': (.08, .085, .105),
           'violet': (.25, .078, .28), 'jade': (.022, .29, .17), 'cornflower': (.14, .27, .54),
           # skin and hair
           'fair': (.93, .52, .38), 'olive-skin': (.65, .31, .14), 'brown-skin': (.33, .145, .07),
           'dark-skin': (.15, .06, .033), 'black-hair': (.007, .006, .008), 'blond': (.5, .33, .11),
           'grey-hair': (.3, .3, .3), 'auburn': (.24, .05, .016)}

# Variant k of a slot keeps the original wardrobe for k = 0; the others take seeded picks
# from short period lists, in a shuffle that never repeats a pick inside one slot.
LISTS = {
    'suit': {'cloth': ['slate', 'coal', 'umber', 'pewter', 'bottle', 'oxblood', 'navy'],
             'hat': ['felt', 'umber', 'stone', 'coal', 'fawn'], 'band': ['coal', 'wine', 'navy', 'umber'],
             'tie': ['wine', 'mustard', 'teal', 'silk'], 'trim': ['felt', 'coal', 'charcoal', 'umber'],
             'style': ['fedora', 'wide', 'bowler', 'fedora']},
    'officer': {'cloth': ['blue', 'ink', 'charcoal', 'navy'], 'hat': ['navy', 'ink', 'coal', 'charcoal'],
                'band': ['navy', 'coal', 'ink', 'charcoal'], 'tie': ['brass', 'brass', 'brass', 'brass'],
                'trim': ['navy', 'ink', 'charcoal', 'coal'], 'style': ['peaked'] * 4},
    'coat': {'cloth': ['camel', 'olive', 'rust', 'stone', 'fawn', 'tan'],
             'hat': ['tweed', 'umber', 'pewter', 'olive', 'sage'], 'band': ['coal', 'umber', 'felt', 'tweed'],
             'tie': ['wine', 'mustard', 'teal', 'cream'], 'trim': ['tweed', 'umber', 'felt', 'olive'],
             'pants': ['chestnut', 'slate', 'umber', 'charcoal'], 'style': ['flat', 'fedora', 'flat', 'bare']},
    'dress': {'cloth': ['wine', 'bottle', 'ink', 'teal', 'plum', 'rose', 'mustard'],
              'hat': ['silk', 'cream', 'coal', 'wine', 'rose'], 'band': ['wine', 'cream', 'plum', 'ink'],
              'tie': ['wine', 'silk', 'cream', 'coal'], 'trim': ['silk', 'cream', 'coal', 'linen'],
              'style': ['wide', 'cloche', 'bare', 'cloche'], 'hem': [-.48, -.40, -.52, -.44]},
}
ORIGINAL = {'suit': dict(cloth='slate', hat='felt', band='coal', tie='wine', trim='felt', pants='slate'),
            'officer': dict(cloth='blue', hat='navy', band='navy', tie='brass', trim='navy', pants='navy'),
            'coat': dict(cloth='camel', hat='tweed', band='coal', tie='wine', trim='tweed', pants='chestnut'),
            'dress': dict(cloth='wine', hat='silk', band='wine', tie='wine', trim='silk', pants='skin')}
SKIN = ['skin', 'fair', 'olive-skin', 'brown-skin', 'dark-skin']
HAIR = ['chestnut', 'black-hair', 'blond', 'grey-hair', 'auburn']


# The first four rounds keep the earlier seeded combinations. Pair the
# new wool and silk colours deliberately: pale piping on a dark skirt,
# darker cuffs on a light coat. Cloth, trim, hat, cut, hem, braid style.
TAILORED = {
    'suit': [
        ('pewter', 'coal', 'coal', 'bowler', -.14, 'vest'),
        ('navy', 'steel', 'pewter', 'wide', -.16, 'plain'),
        ('umber', 'camel', 'fawn', 'flat', -.10, 'vest'),
        ('stone', 'umber', 'cream', 'boater', -.13, 'plain'),
        ('tweed', 'bottle', 'olive', 'fedora', -.18, 'cuffs'),
        ('charcoal', 'pewter', 'charcoal', 'bare', -.12, 'vest'),
        ('marine', 'navy', 'stone', 'boater', -.11, 'plain'),
        ('fawn', 'felt', 'umber', 'wide', -.15, 'cuffs')],
    'officer': [
        ('marine', 'navy', 'navy', 'peaked', -.26, 'cuffs'),
        ('steel', 'coal', 'coal', 'peaked', -.12, 'plain'),
        ('slate', 'ink', 'ink', 'peaked', -.34, 'cuffs'),
        ('coal', 'slate', 'slate', 'peaked', -.16, 'plain'),
        ('cadet', 'navy', 'navy', 'peaked', -.11, 'cuffs'),
        ('midnight', 'steel', 'steel', 'peaked', -.30, 'plain'),
        ('indigo', 'ink', 'ink', 'peaked', -.14, 'cuffs'),
        ('smoke', 'charcoal', 'charcoal', 'peaked', -.35, 'plain')],
    'coat': [
        ('bottle', 'camel', 'felt', 'bowler', -.38, 'cuffs'),
        ('stone', 'umber', 'pewter', 'fedora', -.43, 'cuffs'),
        ('tweed', 'olive', 'umber', 'flat', -.22, 'plain'),
        ('pewter', 'navy', 'coal', 'wide', -.35, 'cuffs'),
        ('umber', 'fawn', 'tweed', 'bare', -.21, 'vest'),
        ('marine', 'stone', 'stone', 'flat', -.27, 'cuffs'),
        ('olive', 'bottle', 'felt', 'fedora', -.44, 'plain'),
        ('oxblood', 'charcoal', 'coal', 'bowler', -.33, 'cuffs')],
    'dress': [
        ('jade', 'cream', 'fawn', 'boater', -.44, 'stripe'),
        ('violet', 'rose', 'violet', 'cloche', -.37, 'cuffs'),
        ('cream', 'navy', 'navy', 'wide', -.51, 'stripe'),
        ('bottle', 'mustard', 'camel', 'bare', -.48, 'vest'),
        ('cornflower', 'ink', 'cream', 'cloche', -.42, 'stripe'),
        ('rose', 'plum', 'plum', 'wide', -.52, 'cuffs'),
        ('charcoal', 'cream', 'cream', 'boater', -.40, 'vest'),
        ('rust', 'silk', 'umber', 'cloche', -.47, 'stripe')],
}


def outfit(model, k):
    """The wardrobe of variant k of a slot: a dict of material names plus hat style and hem."""
    rng = random.Random(f'people/{model}')  # string seeds do not depend on the Python run
    pick = {}
    for key, options in list(LISTS[model].items()) + [('skin', SKIN), ('hair', HAIR)]:
        order = list(options)
        if key in ('cloth', 'hat', 'band', 'tie', 'trim', 'pants', 'skin', 'hair'):
            first = ORIGINAL[model].get(key, {'skin': 'skin', 'hair': 'chestnut'}.get(key))
            rest = [o for o in order if o != first]
            rng.shuffle(rest)
            order = [first] + rest
        pick[key] = order[k % len(order)]
    pick['detail'] = 'plain'
    if k >= 4:
        cloth, trim, hat, style, hem, detail = TAILORED[model][k-4]
        pick.update(cloth=cloth, trim=trim, hat=hat, style=style, hem=hem, detail=detail)
    pick.setdefault('pants', ORIGINAL[model]['pants'] if model != 'suit' else pick['cloth'])
    if model == 'officer':
        pick['pants'] = pick['trim']
    if model == 'dress':
        pick['pants'] = pick['skin']
    pick.setdefault('hem', {'coat': -.32}.get(model, -.12))
    return pick


def wardrobe(look):
    """One paint per colour name, shared across the figure, with the look's skin and hair applied."""
    paints = {k: studio.paint(k, c, roughness=.75) for k, c in COLOURS.items()}
    paints['brass'] = studio.paint('brass', (1, .6, .08), .26)
    paints['skin'] = paints[look['skin']]
    return paints


class Figure:
    """Rigid mesh rig: the pelvis carries a spine and two joint chains per side."""
    def __init__(self, model, look, m, name):
        self.root = joint(None, name, (0, 0, 0))
        self.hip = joint(self.root, 'pelvis', (0, 0, .91))
        self.spine = joint(self.hip, 'spine', (0, 0, 0))
        self.head = joint(self.spine, 'neck', (0, 0, .66))
        self.dress = model == 'dress'
        cloth, trim = m[look['cloth']], m[look['trim']]
        shoulder = .19 if self.dress else .235
        waist = .135 if self.dress else .18
        hem = look['hem']
        loft(self.spine, cloth, (0, 0, 0), (hem, .16 - hem * .44, .21 - hem * .16),
             (0, .155, .206), (.18, .124, waist), (.49, .155, shoulder), (.58, .105, .17))
        if model != 'suit':
            loft(self.spine, trim if self.dress else m['coal'], (0, 0, .18),
                 (-.028, .14, waist + .02), (.028, .14, waist + .02))
        # A contrasting waistcoat, or two woven bands following the
        # skirt flare. Both travel with the garment in every stride.
        if look['detail'] == 'vest':
            loft(self.spine, trim, (0, 0, 0), (.18, .13, waist+.01), (.49, .16, shoulder+.01),
                 (.54, .14, .18))
        elif look['detail'] == 'stripe':
            for start in (.025, .13):
                rings = []
                for z in (hem+start, hem+start+.052):
                    t = z / hem
                    rings.append((z, .16 + t*(.005 - hem*.44), .211 + t*(.004 - hem*.16)))
                loft(self.spine, trim, (0, 0, 0), *rings)
        # Shirt front, wide folded lapels and a contrasting knot.
        mesh(self.spine, m['linen'], [(.17, 0, .29), (.156, .125, .58), (.156, -.125, .58)], [(0, 1, 2)])
        for s in (-1, 1):
            mesh(self.spine, trim, [(.172, 0, .28), (.13, s * .19, .5), (.14, s * .09, .59)], [(0, 1, 2)])
        oval(self.spine, m['brass' if model == 'officer' else look['tie']], (.18, 0, .49), .024, .04, .075)
        if model == 'officer':
            oval(self.spine, m['brass'], (.14, .135, .44), .03, .042, .048)
        self.hat(look, m, trim, cloth)
        self.limbs = {}
        for s in (-1, 1):
            leg = joint(self.hip, 'hip', (0, s * .097, 0))
            knee = joint(leg, 'knee', (0, 0, -layout.LEG))
            foot = joint(knee, 'ankle', (0, 0, -layout.LEG))
            pants = m[look['pants']]
            cuff = .047 if self.dress else .09
            loft(leg, pants, (0, 0, 0), (-.46, .089, .081), (-.06, .126, .102), (.04, .11, .09))
            loft(knee, pants, (0, 0, 0), (-.42, cuff, cuff), (-.14, .096, .084), (.05, .084, .078))
            oval(foot, m['coal'], (.054, 0, -.029), .159, .087, .064)
            arm = joint(self.spine, 'shoulder', (0, s * shoulder, .494))
            elbow = joint(arm, 'elbow', (0, 0, -.31))
            loft(arm, cloth, (0, 0, 0), (-.36, .082, .072), (0, .11, .096), (.065, .066, .063))
            loft(elbow, cloth, (0, 0, 0), (-.255, .073, .064), (.038, .084, .073))
            if look['detail'] == 'cuffs':
                loft(elbow, trim, (0, 0, 0), (-.257, .084, .078), (-.17, .087, .08))
            oval(elbow, m['skin'], (0, 0, -.296), .064, .057, .092)
            self.limbs[s] = leg, knee, foot, arm, elbow
        self.prop = loft(self.limbs[-1][-1], m['coal'], (.054, 0, -.43),
                         (-.145, .038, .035), (.146, .038, .035))

    def hat(self, look, m, trim, cloth):
        head, style = self.head, look['style']
        oval(head, m['skin'], (.016, 0, .049), .14, .122, .18)
        oval(head, m['skin'], (.148, 0, .048), .043, .034, .041)
        # hair is its own paint, so a trouser or hat colour never leaks into it
        oval(head, m[look['hair']], (-.064, 0, .085), .103, .137, .158 if self.dress else .115)
        hat, band = m[look['hat']], m[look['band']]
        if style in ('fedora', 'wide', 'bowler'):
            brim = {'fedora': .24, 'wide': .31, 'bowler': .19}[style]
            if self.dress:
                brim = .264
            loft(head, hat, (0, 0, .146), (0, brim, brim * .91), (.029, brim, brim * .91))
            if style == 'bowler':
                loft(head, band, (0, 0, .152), (0, .18, .165), (.04, .176, .16))
                loft(head, hat, (0, 0, .19), (0, .175, .158), (.05, .165, .15), (.11, .125, .115),
                     (.15, .07, .065), (.163, .02, .02))
            else:
                crown = (0, .17, .152), (.085, .132, .113), (.067, .076, .07)
                if style == 'wide':
                    crown = (0, .17, .152), (.06, .146, .126), (.082, .09, .085)
                loft(head, band, (0, 0, .17), (0, .176, .164), (.051, .167, .15))
                loft(head, hat, (0, 0, .218 if style == 'fedora' else .21), *crown)
            if self.dress:
                oval(head, cloth, (.035, -.167, .204), .071, .042, .068)
        elif style == 'boater':
            loft(head, hat, (0, 0, .15), (0, .282, .26), (.028, .282, .26),
                 (.029, .17, .16), (.14, .17, .16))
            loft(head, band, (0, 0, .18), (0, .174, .164), (.059, .174, .164))
        elif style == 'cloche':
            # Bell hat pulled to the brow: a close helmet with a ribbon and a bow at one side.
            loft(head, hat, (0, 0, .045), (0, .188, .172), (.05, .19, .174), (.13, .182, .166),
                 (.21, .15, .14), (.27, .09, .085), (.3, .03, .03))
            loft(head, band, (0, 0, .09), (0, .192, .178), (.034, .194, .18))
            oval(head, trim, (.05, -.178, .12), .05, .035, .05)
        elif style == 'bare':
            # Hair only; women get a longer bob with a slide, men a side parting.
            oval(head, m[look['hair']], (-.02, 0, .14), .14, .14, .105)
            if self.dress:
                oval(head, band, (.05, -.13, .17), .045, .03, .03)
        else:
            oval(head, m['coal'], (.12, 0, .14), .108, .152, .024)
            if style == 'peaked':
                loft(head, trim, (0, 0, .14), (0, .146, .145), (.063, .173, .168))
                loft(head, cloth, (.026, 0, .20), (0, .187, .18), (.05, .173, .165))
                oval(head, m['brass'], (.17, 0, .19), .025, .041, .048)
            else:
                # flat cap
                oval(head, hat, (.014, 0, .17), .192, .165, .083).rotation_euler.y = radians(9)
                oval(head, band, (.012, 0, .2), .05, .04, .06)

    def pose(self, action, f, direction):
        run = action in layout.RUN
        walk, shoot, fall = action in layout.WALK, action == 'shoot', action == 'fall'
        stride, passing, swing_angle = 0, 0, 0
        if walk:
            stride, passing, swing_angle = layout.walk_phase(action, f, direction, studio.layout.SCALE)
        elif run:
            hip, gait = layout.run_phase(action, f)
            # Twist the shoulders against the leading leg, between -1 and 1.
            stride = max(-1, min(1, (gait[-1][0] - gait[1][0]) / radians(70)))
        lean = (5, 6, 5, 4)[f] if shoot else 2
        angle = (8, 35, 64, 90)[f] if fall else 0
        self.hip.rotation_euler.y = radians(-angle)
        self.hip.location.z = (.89, .74, .46, .164)[f] if fall else .91 - 2*layout.LEG*(1-cos(swing_angle))
        if run:
            self.hip.location.z = hip
            lean = 15
        self.spine.rotation_euler.y = radians(0 if fall else lean)
        self.spine.rotation_euler.z = radians(10 * stride)
        self.head.rotation_euler.y = radians(-8)
        self.head.rotation_euler.z = radians((-16, -3, 14, 3)[f] if action == 'stand' else -10 * stride)
        self.prop.hide_render = not shoot
        for s, (leg, knee, foot, arm, elbow) in self.limbs.items():
            lift = max(0, passing * s)
            swing = stride * s
            leg.rotation_euler.y = -s * swing_angle - radians(19 * lift + (s * 9 if shoot else 0))
            knee.rotation_euler.y = radians(44 * lift)
            if fall:
                # Fold the near knee on the way down, then let the legs settle apart.
                bend = (7, 26, 32, 11)[f] if s == -1 else (4, 15, 9, 0)[f]
                leg.rotation_euler.y = radians(-bend)
                knee.rotation_euler.y = radians(2 * bend)
            foot.rotation_euler.y = -(leg.rotation_euler.y + knee.rotation_euler.y) * (1 if walk else .75)
            arm.rotation_euler.x = radians(s * ((18, 37, 58, 42)[f] if fall else 6))
            arm.rotation_euler.y = .72 * s * swing_angle + radians(8)
            elbow.rotation_euler.y = radians(-17 - 9 * abs(swing))
            if run:
                # One stride over twelve frames: planted, pushed off, tucked, reached forward.
                thigh, bend, ankle = gait[s]
                leg.rotation_euler.y, knee.rotation_euler.y, foot.rotation_euler.y = thigh, bend, ankle
                # The arm swings against its own side's leg.
                arm.rotation_euler.y = -.85 * thigh + radians(10)
                elbow.rotation_euler.y = radians(-79)
            if shoot and s == -1:
                arm.rotation_euler.y = radians((-78, -88, -83, -78)[f])
                elbow.rotation_euler.y = radians(-15)


def main(output):
    output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Sky')
    studio.rig(scene)
    for name in layout.OUTFITS:
        model = name.rstrip(digits)
        k = int(name[len(model):] or 0)
        look = outfit(model, k)
        paints = wardrobe(look)
        figure = Figure(model, look, paints, name)
        poses = (*layout.POSES, 'run', *layout.WALK[1:], *layout.RUN[1:])
        if '--run-only' in sys.argv:
            poses = layout.RUN
        elif '--walk-only' in sys.argv:
            poses = layout.WALK
        for pose in poses:
            for f in range(layout.FRAMES):
                for d in range(layout.DIRECTIONS):
                    figure.pose(pose, f, d)
                    figure.root.rotation_euler.z = layout.yaw(d)
                    scene.render.filepath = str(output / layout.filename(name, pose, d, f))
                    bpy.ops.render.render(write_still=True)
                    studio.remove_stamps(Path(scene.render.filepath))
        for obj in list(figure.root.children_recursive) + [figure.root]:
            bpy.data.objects.remove(obj, do_unlink=True)
        for paint in {id(p): p for p in paints.values()}.values():
            bpy.data.materials.remove(paint)


if __name__ == '__main__':
    main(Path(sys.argv[sys.argv.index('--') + 1]).resolve())
