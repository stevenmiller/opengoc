# SPDX-License-Identifier: GPL-3.0-or-later
"""Original jointed street figures. Run in background Blender, with -- <output>."""
import sys
from math import cos, pi, radians, sin, sqrt
from pathlib import Path
from string import digits

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from people import clothes, gestures, layout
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


# Everybody is drawn a little larger than life about the soles of the feet: at street size a true scale loses
# the shirt fronts and badges that tell people apart. The camera is shared with the cars and stays put.
STATURE = 1.21
WOMAN = .95  # of a man's height

def wardrobe(look):
    """One paint per colour name, shared across the figure, with the look's own skin applied."""
    paints = {k: studio.paint(k, c, roughness=.75) for k, c in clothes.COLOURS.items()}
    paints.update((k, studio.paint(k, c, .26)) for k, c in clothes.METAL.items())
    for paint in paints.values():
        # wool and cotton hardly shine, which keeps the dark and the deep blue cloth from greying
        paint.node_tree.nodes['Principled BSDF'].inputs['Specular IOR Level'].default_value = .12
    for name, glow in clothes.GLOW.items():
        shader = paints[name].node_tree.nodes['Principled BSDF']
        shader.inputs['Emission Color'].default_value = (*clothes.COLOURS[name], 1)
        shader.inputs['Emission Strength'].default_value = glow
    paints['skin'] = paints[look['skin']]
    return paints


# Falling forwards: the knees give, then the body tips onto its hands and goes flat. Angles from upright in
# degrees, forwards positive for the body, back positive for thigh and shin; then the height of the pelvis.
FORWARD = ((22, -35, 25, .80), (30, -25, 85, .46), (68, 40, 88, .40), (90, 90, 90, .164))
# Shoulder and elbow per side, forwards negative; on the ground both lie in its plane instead, out from the side.
REACH = (((-30, -45), (4, -20)), ((-34, -60), (-20, -35)), ((-92, -8), (-80, -14)))
# How a body lies, and the chalk line after it (chalk_pose.py): shoulder and elbow, degrees out from the side.
SPRAWL = {1: (108, 4), -1: (42, -22)}  # face down
THROWN = {-1: (60, 24), 1: (28, -14)}  # on the back
SPREAD = 9  # each leg out from the middle, degrees

# Going down on one knee, then crouching low. Per picture: pelvis height, body lean and head nod (forwards positive),
# then thigh and knee of the front leg and of the kneeling leg (thigh forwards negative, knee bend positive), and
# shoulder and elbow of both arms. The feet stay on the ground in every picture.
KNEEL = ((.84, 14, -8, (-22, 40), (8, 30), (-20, -30)),
         (.58, 22, -4, (-62, 85), (15, 80), (-30, -40)),
         (.49, 12, -8, (-80, 85), (5, 82), (-35, -45)),
         (.42, 40, 15, (-95, 115), (-10, 110), (-50, -70)))
# Squatting on the heels with the thighs level, then leaning forwards and rising onto the feet.
# Pelvis height, lean, head nod, then thigh and knee of the near leg (rising first) and the far leg; arms.
SIT = ((.50, -8, -6, (-88, 88), (-88, 88), (-40, -50)),
       (.53, 15, -6, (-70, 75), (-86, 84), (-35, -45)),
       (.68, 30, -2, (-50, 65), (-46, 62), (-25, -30)),
       (.84, 12, -8, (-20, 32), (-16, 26), (-8, -22)))
# Lying face down: on hands and knees, down on the elbows, flat, and flat with the head and one arm raised.
LIE_ELBOWS = (82, 62, 92, .26)
# A burning person runs with the arms thrown up and waving, the head back.
FLAIL = ((-150, -115), (-125, -160), (-160, -125), (-115, -150))


class Figure:
    """Rigid mesh rig: the pelvis carries a spine and two joint chains per side."""
    def __init__(self, model, look, m, name):
        self.woman = model == 'dress'
        self.stature = STATURE * (WOMAN if self.woman else 1)
        self.root = joint(None, name, (0, 0, 0))
        self.root.scale = (self.stature,) * 3
        self.hip = joint(self.root, 'pelvis', (0, 0, .91))
        self.spine = joint(self.hip, 'spine', (0, 0, 0))
        self.head = joint(self.spine, 'neck', (0, 0, .66))
        self.head.scale = (.90,) * 3
        self.look, self.paints = look, m
        shoulder = .172 if self.woman else .226
        if self.woman:
            self.blouse()
        else:
            self.jacket()
        self.hat(look, m)
        cloth, skin = m[look['cloth']], m['skin']
        bare = self.woman and look['cloth'] != 'spruce'  # arms out of a sleeveless or short-sleeved top
        self.limbs = {}
        for s in (-1, 1):
            leg = joint(self.hip, 'hip', (0, s * (.075 if self.woman else .097), 0))
            knee = joint(leg, 'knee', (0, 0, -layout.LEG))
            foot = joint(knee, 'ankle', (0, 0, -layout.LEG))
            pants = m[look['pants']]
            if self.woman:
                loft(leg, pants, (0, 0, 0), (-.46, .062, .058), (-.06, .095, .082), (.04, .09, .08))
                # The skirt gives with the thigh, or the front leg would come through it at every stride.
                loft(leg, m[look['skirt']], (0, 0, 0), (look['hem'] + .06, .098, .084), (-.06, .102, .088), (.04, .09, .08))
                loft(knee, pants, (0, 0, 0), (-.42, .040, .040), (-.16, .068, .060), (.05, .062, .058))
                oval(foot, m['coal'], (.040, 0, -.034), .118, .056, .052)
            else:
                # loose trousers, falling straight onto the shoe
                loft(leg, pants, (0, 0, 0), (-.46, .102, .095), (-.06, .124, .100), (.04, .11, .09))
                loft(knee, pants, (0, 0, 0), (-.40, .098, .092), (.05, .100, .094))
                oval(foot, m['coal'], (.054, 0, -.029), .159, .087, .064)
            arm = joint(self.spine, 'shoulder', (0, s * shoulder, .494))
            elbow = joint(arm, 'elbow', (0, 0, -.31))
            if self.woman:
                upper, lower = ((.058, .054), (.046, .044)) if bare else ((.080, .074), (.070, .066))
            else:
                upper, lower = (.086, .075), (.077, .070)
            loft(arm, skin if bare else cloth, (0, 0, 0), (-.33, *lower), (0, *upper), (.055, .05, .05))
            if look['cloth'] == 'marine':  # short puffed sleeves
                loft(arm, cloth, (0, 0, 0), (-.17, .078, .074), (-.02, .088, .080), (.07, .055, .055))
            loft(elbow, skin if bare else cloth, (0, 0, 0), (-.25, *(.9*r for r in lower)), (.036, *lower))
            if look['cut'] == 'tunic':     # black gauntlets
                loft(elbow, m['coal'], (0, 0, 0), (-.27, .085, .078), (-.12, .098, .090))
            elif not bare:                 # a line of shirt or fur at the wrist
                loft(elbow, m['fur' if self.woman else 'shirt'], (0, 0, 0), (-.276, .070, .064), (-.246, .072, .066))
            oval(elbow, m['coal'] if look['cut'] == 'tunic' else skin, (0, 0, -.31),
                 *((.044, .040, .080) if self.woman else (.062, .055, .088)))
            self.limbs[s] = leg, knee, foot, arm, elbow
        self.prop = loft(self.limbs[-1][-1], m['coal'], (.054, 0, -.43),
                         (-.145, .038, .035), (.146, .038, .035))

        self.paper = loft(self.limbs[1][-1], m['shirt'], (0, 0, -.42),
                          (-.09, .026, .026), (.08, .026, .026))
        self.puffs = [oval(self.spine, m['silver'], (0, 0, 0), .029, .029, .044) for _ in range(3)]
        for obj in [self.paper, *self.puffs]:
            obj.hide_render = True

    # Straight jacket or coat with square shoulders: height above the hip, half depth, half width.
    BODY = (0, .142, .182), (.18, .138, .188), (.47, .144, .222), (.545, .122, .206), (.60, .075, .095)

    def chest(self, y, z):
        """How far the front of the jacket stands out at this height and side."""
        rings = ((-.4, .150, .196), *self.BODY)
        for (z0, d0, w0), (z1, d1, w1) in zip(rings, rings[1:]):
            if z <= z1:
                break
        t = min(1, max(0, (z - z0) / (z1 - z0)))
        depth, width = d0 + (d1 - d0)*t, w0 + (w1 - w0)*t
        # Lofts have twelve flat sides, so stay a little clear of the true curve.
        return depth * sqrt(max(0, 1 - (y/width)**2)) + .012

    def strip(self, material, points, face=1, lift=0.0):
        """A band lying on the jacket: (centre, half width, height) from top to bottom."""
        # Follow every bend of the chest, or it pokes through the band.
        for z in (ring[0] for ring in self.BODY):
            for i, ((a0, h0, z0), (a1, h1, z1)) in enumerate(zip(points, points[1:])):
                if z1 < z < z0:
                    t = (z0 - z) / (z0 - z1)
                    points = [*points[:i+1], (a0 + (a1-a0)*t, h0 + (h1-h0)*t, z), *points[i+1:]]
                    break
        vertices = [(face*(self.chest(y, z) + lift), y, z) for mid, half, z in points for y in (mid-half, mid+half)]
        mesh(self.spine, material, vertices, [(i, i+1, i+3, i+2) for i in range(0, len(vertices)-2, 2)])

    def jacket(self):
        look, m = self.look, self.paints
        hem, cut = look['hem'], look['cut']
        long = hem < -.3
        loft(self.spine, m[look['cloth']], (0, 0, 0),
             (hem, .160 if long else .142, .206 if long else .186), *self.BODY)
        # the collar shows white all round the neck
        loft(self.spine, m['patrol' if cut == 'tunic' else 'shirt'], (0, 0, 0), (.565, .108, .118), (.625, .086, .090))
        if cut == 'tunic':
            self.uniform()
            return
        front = m[look['front']]
        waist = .20 if cut == 'navy' else -.05
        if cut == 'tobacco':
            # buttoned up, with a narrow tie down the front
            self.strip(front, [(0, .026, .55), (0, .030, .30), (0, .020, .02)], lift=.006)
        else:
            half = .072 if look['front'] in ('shirt', 'navy') else .050
            self.strip(front, [(0, half, .575), (0, half, .30), (0, half - .012, waist)])
        self.strip(m['shirt'], [(0, .080, .595), (0, .066, .53), (0, .020, .41)], lift=.004)
        for s in (-1, 1):
            self.strip(m[look['trim']], [(s*.092, .018, .575), (s*.105, .032, .47), (s*.080, .012, .25)], lift=.006)

    def uniform(self):
        """A buttoned tunic: shield, belt plate and a brown strap from the right shoulder, front and back."""
        m = self.paints
        loft(self.spine, m['harness'], (0, 0, .13), (-.024, .147, .194), (.024, .147, .194))
        for face in (1, -1):
            self.strip(m['harness'], [(-.165 + .055*i, .045, .56 - .066*i) for i in range(7)], face, .008)
        for z in (.27, .37, .47):
            oval(self.spine, m['brass'], (.150, 0, z), .024, .024, .024)
        oval(self.spine, m['brass'], (.140, .125, .42), .040, .062, .070)
        oval(self.spine, m['brass'], (.152, 0, .13), .026, .058, .040)

    def blouse(self):
        """A slim top and a narrow skirt, deep enough front to back for the stride."""
        look, m, top = self.look, self.paints, self.look['cloth']
        cloth, trim = m[top], m[look['trim']]
        loft(self.spine, m[look['skirt']], (0, 0, 0), (look['hem'], .235, .162), (-.16, .172, .172), (.02, .108, .132))
        if top == 'spruce':
            # a boxy jacket with fur at the collar, down the front and round the hem
            loft(self.spine, cloth, (0, 0, 0), (-.09, .150, .186), (.18, .122, .150), (.47, .128, .176),
                 (.545, .105, .150), (.59, .070, .085))
            loft(self.spine, trim, (0, 0, 0), (-.125, .152, .188), (-.075, .156, .192))
            loft(self.spine, trim, (0, 0, 0), (.53, .118, .142), (.60, .082, .092))
            mesh(self.spine, trim, [(.158, -.034, -.09), (.158, .034, -.09), (.138, -.036, .20), (.138, .036, .20),
                                    (.140, -.052, .55), (.140, .052, .55)], [(0, 1, 3, 2), (2, 3, 5, 4)])
            return
        neck = .56 if top == 'marine' else .455
        loft(self.spine, m['skin'], (0, 0, 0), (.40, .100, .140), (.50, .098, .158), (.55, .080, .130), (.62, .052, .055))
        loft(self.spine, cloth, (0, 0, 0), (-.05, .134, .158), (.14, .100, .122), (.38, .128, .150),
             (.455, .112, .164), (neck + .01, *((.075, .110) if top == 'marine' else (.108, .160))))
        if top == 'marine':
            loft(self.spine, m['scarlet'], (0, 0, .10), (-.026, .112, .136), (.026, .112, .134))
        else:
            loft(self.spine, trim, (0, 0, 0), (.425, .120, .171), (.468, .114, .167))
            loft(self.spine, trim, (0, 0, -.06), (-.022, .143, .168), (.022, .137, .162))
            for s in (-1, 1):  # shoulder straps
                mesh(self.spine, trim, [(.112, s*.070, .45), (.112, s*.100, .45), (.080, s*.070, .56), (.080, s*.100, .55)],
                     [(0, 1, 3, 2)])

    def hat(self, look, m):
        head, style, hair = self.head, look['style'], m[look['hair']]
        oval(head, m['skin'], (.016, 0, .049), .14, .122, .18)
        oval(head, m['skin'], (.148, 0, .048), .043, .034, .041)
        # hair is its own paint, so a trouser or hat colour never leaks into it
        oval(head, hair, (-.064, 0, .085), .103, .137, .158 if self.woman else .115)
        if self.woman and look['hair'] == 'black-hair' and look['skin'] == 'skin':
            for s in (-1, 1):  # a bob, cut level with the chin
                oval(head, hair, (.010, s*.112, .030), .085, .040, .125)
        elif self.woman:       # long hair, down on the shoulders
            oval(head, hair, (-.095, 0, -.045), .075, .140, .230)
        hat, band = m[look['hat']], m[look['band']]
        if style in ('fedora', 'banded'):
            brim = .225 if style == 'fedora' else .205
            loft(head, hat, (0, 0, .135), (0, brim, brim * .93), (.030, brim, brim * .93))
            loft(head, band, (0, 0, .160), (0, .180, .168), (.060, .172, .160))
            loft(head, hat, (0, 0, .218), (0, .174, .160), (.070, .146, .128), (.088, .080, .072))
        elif style == 'peaked':
            oval(head, m['coal'], (.12, 0, .14), .108, .152, .024)
            loft(head, band, (0, 0, .14), (0, .146, .145), (.063, .173, .168))
            loft(head, hat, (.026, 0, .20), (0, .205, .195), (.05, .190, .180))
            oval(head, m['brass'], (.185, 0, .19), .025, .041, .048)
        elif style == 'bare':
            oval(head, hair, (-.015, 0, .150), .145, .138, .105)
        else:
            # a close hat pulled down to the brow, with a turned-up brim on the wider one
            loft(head, hat, (-.012, 0, .110), (0, .170, .154), (.06, .166, .150), (.12, .120, .110), (.145, .04, .04))
            if style == 'brimmed':
                loft(head, hat, (0, 0, .105), (0, .195, .180), (.050, .222, .204))
            else:
                loft(head, band, (-.012, 0, .108), (0, .176, .159), (.026, .175, .158))

    def act(self, action, f):
        """The extra blocks (layout.ACTS): kneeling, lying, squatting and the burning run and fall."""
        self.prop.hide_render = True
        self.hip.location.x = 0
        self.spine.rotation_euler.y = self.spine.rotation_euler.z = 0
        self.head.rotation_euler.z = 0
        for limb in self.limbs.values():
            limb[0].rotation_euler.x = limb[4].rotation_euler.x = 0
        if action == 'burn':
            hip, gait = layout.run_phase('run', f)
            self.hip.rotation_euler.y, self.hip.location.z = 0, hip
            self.spine.rotation_euler.y = radians(10)
            self.head.rotation_euler.y = radians(-22)
            for s, (leg, knee, foot, arm, elbow) in self.limbs.items():
                leg.rotation_euler.y, knee.rotation_euler.y, foot.rotation_euler.y = gait[s]
                arm.rotation_euler.x = radians(s * 18)
                arm.rotation_euler.y = radians(FLAIL[f][s < 0])
                elbow.rotation_euler.y = radians(-35)
            return
        if action == 'burnfall':
            self.forward(f)
            self.plant()
            return
        if action == 'lie':
            if f == 1:
                self.forward(2)
                body, thigh, shin, height = LIE_ELBOWS
                self.hip.rotation_euler.y, self.hip.location.z = radians(body), height
                for s, (leg, knee, foot, arm, elbow) in self.limbs.items():
                    leg.rotation_euler.y, knee.rotation_euler.y = radians(thigh - body), radians(shin - thigh)
                    arm.rotation_euler.x = radians(s * 14)
                    arm.rotation_euler.y, elbow.rotation_euler.y = radians(-38), radians(-95)
            else:
                self.forward((2, None, 3, 3)[f])
            if f in (0, 2):
                # Brace with both hands, then tuck the forearms beneath the head.
                self.head.rotation_euler.y = radians(-31 if f == 0 else -20)
                for s, (_, _, _, arm, elbow) in self.limbs.items():
                    arm.rotation_euler.x = radians(s * (23 if f == 0 else 132))
                    elbow.rotation_euler.x = radians(-s * (12 if f == 0 else 65))
            if f == 3:
                # Pushing up on one arm, the head lifted off the ground.
                self.head.rotation_euler.y = radians(-48)
                arm, elbow = self.limbs[1][3:]
                arm.rotation_euler.x, elbow.rotation_euler.x = radians(70), radians(95)
            self.plant()
            return
        table = KNEEL if action == 'kneel' else SIT
        hip, lean, nod, near, far, (shoulder, bend) = table[f]
        self.hip.rotation_euler.y, self.hip.location.z = 0, hip
        self.spine.rotation_euler.y = radians(lean)
        self.head.rotation_euler.y = radians(nod)
        for s, (leg, knee, foot, arm, elbow) in self.limbs.items():
            thigh, bent = near if s == -1 else far
            leg.rotation_euler.y, knee.rotation_euler.y = radians(thigh), radians(bent)
            # Soles flat, except the kneeling leg rests on its toes.
            kneeling = action == 'kneel' and s == 1 and f >= 2
            foot.rotation_euler.y = 0 if kneeling else -(leg.rotation_euler.y + knee.rotation_euler.y)
            arm.rotation_euler.x = radians(s * 8)
            arm.rotation_euler.y, elbow.rotation_euler.y = radians(shoulder), radians(bend)

    def pose(self, action, f, direction):
        for obj in [self.paper, *self.puffs]:
            obj.hide_render = True
        self.prop.scale.z = 1
        self.limbs[1][3].rotation_euler.z = 0
        if action in layout.EXTRA:
            return gestures.gesture(self, action[:-1], int(action[-1])*4+f, direction)
        if action in layout.ACTS:
            return self.act(action, f)
        run = action in layout.RUN
        walk, shoot, fall = action in layout.WALK, action == 'shoot', action == 'fall'
        stride, passing, swing_angle = 0, 0, 0
        if walk:
            stride, passing, swing_angle = layout.walk_phase(action, f, direction, self.stature*studio.layout.SCALE)
        elif run:
            hip, gait = layout.run_phase(action, f)
            # Twist the shoulders against the leading leg, between -1 and 1.
            stride = max(-1, min(1, (gait[-1][0] - gait[1][0]) / radians(70)))
        lean = (5, 6, 5, 4)[f] if shoot else 2
        angle = (8, 35, 64, 90)[f] if fall else 0
        self.hip.rotation_euler.y = radians(-angle)
        self.hip.location.x = 0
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
        # The people who fall forwards are drawn in the odd directions only, the others in the even ones
        # (street_draw.rs: fall_direction). Both lie with the head at the same end as the chalk line after them.
        for limb in self.limbs.values():
            limb[0].rotation_euler.x = limb[4].rotation_euler.x = 0
        if fall and direction % 2:
            self.forward(f)
        elif fall and f == layout.FRAMES - 1:
            # On his back, the arms and legs as the chalk line round him will show them.
            for s, (leg, knee, foot, arm, elbow) in self.limbs.items():
                leg.rotation_euler.x = radians(s * SPREAD)
                shoulder, bend = THROWN[s]
                arm.rotation_euler.x, elbow.rotation_euler.x = radians(s * shoulder), radians(s * bend)
                arm.rotation_euler.y = elbow.rotation_euler.y = 0
        if fall:
            self.plant()

    def plant(self):
        """Keep the feet on the spot the person stood on: a falling body reaches away from it."""
        reach = 0
        for leg, knee, *_ in self.limbs.values():
            thigh = self.hip.rotation_euler.y + leg.rotation_euler.y
            reach += layout.LEG * (sin(thigh) + sin(thigh + knee.rotation_euler.y))
        self.hip.location.x = reach / len(self.limbs)

    def forward(self, f):
        body, thigh, shin, height = FORWARD[f]
        self.hip.rotation_euler.y, self.hip.location.z = radians(body), height
        flat = f == layout.FRAMES - 1
        self.head.rotation_euler.y = radians(-8 if flat else -18)
        self.head.rotation_euler.z = radians(62 if flat else 0)
        for s, (leg, knee, foot, arm, elbow) in self.limbs.items():
            leg.rotation_euler.x = radians(s * (SPREAD if flat else 4))
            leg.rotation_euler.y, knee.rotation_euler.y = radians(thigh - body), radians(shin - thigh)
            # Soles down while standing, toes along the ground once the knees are on it.
            foot.rotation_euler.y = radians(-shin if f == 0 else 60)
            if flat:
                shoulder, bend = SPRAWL[s]
                arm.rotation_euler.x, elbow.rotation_euler.x = radians(s * shoulder), radians(s * bend)
                arm.rotation_euler.y = elbow.rotation_euler.y = 0
            else:
                shoulder, bend = REACH[f][s < 0]
                arm.rotation_euler.x = radians(s * 10)
                arm.rotation_euler.y, elbow.rotation_euler.y = radians(shoulder), radians(bend)


def main(output):
    output.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.world = bpy.data.worlds.new('Sky')
    studio.rig(scene)
    only = [a for a in sys.argv[sys.argv.index('--')+2:] if not a.startswith('--')]
    selected = {a.split("=", 1)[1] for a in sys.argv if a.startswith("--pose=")}
    directions = range(layout.DIRECTIONS)
    outfits = layout.OUTFITS
    if '--strip' in sys.argv:
        directions, outfits = (3,), ('suit',)
    for name in outfits:
        model = name.rstrip(digits)
        if only and model not in only and name not in only:
            continue
        k = int(name[len(model):] or 0)
        look = clothes.outfit(model, k)
        paints = wardrobe(look)
        figure = Figure(model, look, paints, name)
        poses = (*layout.POSES, 'run', *layout.WALK[1:], *layout.RUN[1:])
        if '--run-only' in sys.argv:
            poses = layout.RUN
        elif '--walk-only' in sys.argv:
            poses = layout.WALK
        elif '--fall-only' in sys.argv:
            poses = ('fall',)
        elif '--acts-only' in sys.argv:
            poses = layout.ACTS
        elif '--gestures-only' in sys.argv:
            poses = layout.EXTRA
        else:
            poses = (*poses, *layout.ACTS, *layout.EXTRA)
        for pose in poses:
            if selected and pose not in selected and pose.rstrip(digits) not in selected:
                continue
            for f in range(layout.FRAMES):
                for d in directions:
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
