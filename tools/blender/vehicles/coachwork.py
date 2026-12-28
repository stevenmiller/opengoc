# SPDX-License-Identifier: GPL-3.0-or-later
"""Hand-built coachwork studies, in metres. The street studio supplies the finishes and chassis."""
from math import cos, pi, sin, tau

import bmesh
import bpy


SIDES = (-1, 1)


def shell(m, material, rings, *, loop=False):
    """Join corresponding stations. Keep the pressed faces smooth, the end caps flat."""
    n = len(rings[0])
    vertices = [p for ring in rings for p in ring]
    faces = []
    for j in range(len(rings) if loop else len(rings) - 1):
        a, b = j * n, (j + 1) % len(rings) * n
        for i in range(n):
            k = (i + 1) % n
            faces.append((a+i, a+k, b+k, b+i))
    if not loop:
        faces.extend([tuple(reversed(range(n))), tuple(range(len(vertices)-n, len(vertices)))])
    mesh = bpy.data.meshes.new('Coachwork')
    mesh.from_pydata(vertices, [], faces)
    # Opposite wings and wheel faces use mirror-image cross sections.
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.to_mesh(mesh)
    bm.free()
    for face in mesh.polygons:
        face.use_smooth = len(face.vertices) == 4
    obj = bpy.data.objects.new('Coachwork', mesh)
    bpy.context.collection.objects.link(obj)
    return m.finish(obj, material)


def outline(left, right, low, high, radius, nose=None):
    nose = nose or radius
    corners = ((right-nose, high-nose, nose), (left+radius, high-radius, radius),
               (left+radius, low+radius, radius), (right-nose, low+nose, nose))
    for quadrant, (x, y, r) in enumerate(corners):
        for i in range(9):
            a = quadrant*pi/2 + i*pi/16
            yield x + r*cos(a), y + r*sin(a)


def deck(z, back, front, width, radius):
    return [(x, y, z) for x, y in outline(back, front, -width, width, radius, min(.165, radius))]


def loft(m, material, *stations):
    shell(m, material, [deck(*row) for row in stations])


def bead(m, material, thickness, points):
    m.piping(points + points[:1], thickness, material)


def wheel(m, body, x, y, z, side, white, rear=False):
    # The same wire wheel also hangs on the tail, or in a front wing well.
    def point(r, a, depth):
        u, v = r*cos(a), side*depth
        return (x+v, y+u, z+r*sin(a)) if rear else (x+u, y+v, z+r*sin(a))

    def turn(material, section):
        shell(m, material, [[point(r, i*tau/48, depth) for r, depth in section]
                            for i in range(48)], loop=True)

    def ring(r, depth, gauge, material):
        bead(m, material, gauge, [point(r, i*tau/48, depth) for i in range(48)])

    turn(m.rubber, [(.247, -.08), (.32, -.11), (.374, -.093), (.407, -.053), (.41, 0),
                    (.407, .053), (.374, .093), (.334, .111), (.255, .105), (.243, .08)])
    if white:
        turn(m.ivory, [(.26, .101), (.354, .098), (.35, .113), (.314, .119), (.26, .115)])
    else:
        ring(.318, .11, .004, m.rubber)
    turn(body, [(.209, .02), (.265, .02), (.267, .112), (.241, .12), (.211, .085)])
    ring(.249, .118, .011, m.chrome)
    ring(.212, .086, .007, m.chrome)
    axis = 'x' if rear else 'y'
    m.disc(point(0, 0, 0), .225, .06, m.dark, axis)
    for i in range(16):
        a = tau*i/16
        for s in SIDES:
            m.piping([point(.067, a, .125), point(.218, a+s*.54, .076)], .006, m.chrome)
    m.disc(point(0, 0, .095), .094, .092, body, axis)
    m.disc(point(0, 0, .144), .072, .039, m.chrome, axis)
    m.disc(point(0, 0, .163), .034, .012, body, axis)


def sweep(knots):
    """Cubic spans with shared endpoints, from the running board to the outer tip."""
    yield knots[0]
    for j in range(0, len(knots)-1, 3):
        for i in range(1, 17):
            t = i/16
            u = 1-t
            yield tuple(a*u**3 + 3*b*u*u*t + 3*c*u*t*t + d*t**3
                        for a, b, c, d in zip(*knots[j:j+4]))


def wing(m, enamel, x, side, flowing):
    front = x > 0
    sign = 1 if front else -1
    if front and not flowing:
        path = [(-1.17, .355), (-.75, .355), (-.58, .997), (-.03, .997),
                (.34, .997), (.39, .81), (.705, .79)]
    elif front:
        path = [(-1.43, .355), (-.83, .355), (-.65, 1.038), (.015, 1.038),
                (.39, 1.038), (.60, .80), (.692, .565)]
    elif flowing:
        path = [(-.94, .355), (-.56, .355), (-.64, 1.026), (-.014, 1.026),
                (.55, 1.026), (.48, .44), (.746, .362)]
    else:
        path = [(-.72, .355), (-.46, .355), (-.57, .984), (0, .984),
                (.53, .984), (.485, .535), (.64, .37)]
    # A rolled lip either side of a convex crown. Fade the crown to a flat step.
    section = [(.50, -.065), (.625, -.026), (.738, -.004), (.808, 0), (.892, -.013),
               (.962, -.047), (.986, -.084), (.985, -.109), (.959, -.110),
               (.936, -.073), (.858, -.047), (.755, -.041), (.605, -.07), (.50, -.106)]
    rows = []
    for dx, z in sweep(path):
        crown = min(1, (z-.355)*3)
        rows.append([(x+sign*dx, side*y, z+dz*crown-(.048 if k > 7 else 0)*(1-crown))
                     for k, (y, dz) in enumerate(section)])
    shell(m, enamel, rows)
    m.piping([row[6] for row in rows], .013, m.chrome if flowing else enamel)
    if flowing:
        m.piping([row[4] for row in rows], .009, enamel)


def underframe(m, body, long_frame, painted_wings, flowing, white):
    extra = .46 if long_frame else 0
    m.block((-extra/2, 0, .433), (4.18+extra, 1.13, .25), m.rubber, .07)
    rear = (-.655 if flowing else -.881)-extra
    nose = .214 if flowing else .439
    mid = (rear+nose)/2
    for side in SIDES:
        m.block((mid, side*.756, .321), (nose-rear, .462, .067), m.dark, .03)
        for y in (.805, .866, .927):
            m.piping([(rear+.088, side*y, .355), (nose-.084, side*y, .355)], .008, m.zinc)
        m.block((mid, side*.983, .32), (nose-rear, .028, .035), m.chrome, .013)
        for x in (-1.51-extra, 1.51):
            wheel(m, body, x, side*.804, .41, side, white)
            wing(m, body if painted_wings else m.dark, x, side, flowing)
    for end, reach in ((1, 2.313), (-1, 2.37+extra)):
        for z in (.318, .419):
            m.piping([(end*(reach-.124*(y/.93)**4), y, z) for y in (i*.093 for i in range(-10, 11))],
                     .032, m.chrome)
        for side in SIDES:
            m.block((end*(reach-.117), side*.923, .369), (.063, .047, .158), m.chrome, .021)
            m.block((end*(reach-.011), side*.475, .38), (.069, .055, .27), m.chrome)
            m.block((end*(reach-.17), side*.48, .37), (.32, .062, .065), m.dark)
            m.disc((.12-reach, side*.638, .642), .077, .102, m.chrome, 'x')
            m.disc((.055-reach, side*.638, .642), .061, .027, m.red, 'x')
            m.piping([(.13-reach, side*.64, .62), (.22-reach, side*.64, .37)], .024, m.dark)


def bonnet(m, body, start, flowing, roadster):
    # Crown the bonnet in section; taper it in plan towards the radiator.
    def vent(t, offset, side):
        y = .57 - .166*(t-start-.1)/(1.85-start)
        return (t, side*(y+offset))

    def hoop(x, w, top, bottom, r):
        return [(x, y, z-.06*(y/w)**2 if z > top-r-.001 else z)
                for y, z in outline(-w, w, bottom, top, r)]

    shell(m, body, [hoop(x, w, z, .487, .166) for x, w, z in
                    ((start-.1, .595, 1.257), (start+.1, .57, 1.253), (1.95, .404, 1.21), (2.048, .392, 1.2))])
    bead(m, m.chrome, .014, hoop(start+.102, .571, 1.255, .498, .166))
    m.piping([(start, 0, 1.261), (2.052, 0, 1.215)], .013, m.chrome)
    shell(m, m.chrome, [hoop(x, w, z, b, .157) for x, w, z, b in
                        ((1.997, .41, 1.222, .415), (2.094, .415, 1.224, .405), (2.14, .393, 1.202, .43))])
    shell(m, m.rubber, [hoop(x, .348, 1.155, .467, .122) for x in (2.136, 2.145)])
    for n in range(-10, 11):
        f = (n/10)**2
        m.piping([(2.149, .031*n, .478+.034*f), (2.149, .031*n, 1.14-.093*f)], .006, m.zinc)
    m.piping([(2.151, 0, .477), (2.151, 0, 1.165)], .013, m.chrome)
    m.disc((2.046, 0, 1.242), .054, .05, m.chrome, 'z')
    m.piping([(2.033, -.67, .892), (2.033, .67, .892)], .025, m.chrome)
    for side in SIDES:
        for n in range(13):
            x = (1.016 if roadster else .862) + n*.060
            rake = .077 if flowing else .024
            for offset, mat, radius in [(0, m.dark, .016), (.011, body, .013)]:
                edge = x + (.023 if offset else 0)
                m.piping([(*vent(edge, offset, side), .772), (*vent(edge-rake, offset, side), 1.024)], radius, mat)
        y = side*.613
        m.piping([(2.031, y, .843), (2.031, y, 1.035)], .033, m.chrome)
        for x, r, depth, mat in ((2.001, .147, .214, m.chrome), (2.106, .161, .052, m.chrome),
                                 (2.132, .134, .041, m.lamp)):
            m.disc((x, y, 1.047), r, depth, mat, 'x')
        if roadster:
            m.disc((2.096, side*.513, .696), .094, .13, m.chrome, 'x')
            m.disc((2.162, side*.513, .696), .072, .031, m.lamp, 'x')
            m.piping([(2.102, side*.515, .63), (2.088, side*.515, .422)], .019, m.chrome)


def pane(m, frame, project, left, right, low, high, r):
    # Project a recessed, gasketed pane onto a raked wall.
    points = [project(u, z) for u, z in outline(left, right, low, high, r)]
    mesh = bpy.data.meshes.new('Glazing')
    mesh.from_pydata(points, [], [tuple(range(len(points)))])
    obj = bpy.data.objects.new('Glazing', mesh)
    bpy.context.collection.objects.link(obj)
    m.finish(obj, m.glass)
    bead(m, frame, .023, points)


def handle(m, x, side, y, z, direction=-1):
    m.disc((x, side*y, z), .028, .046, m.chrome)
    m.piping([(x, side*(y+.017), z), (x+direction*.109, side*(y+.025), z)], .014, m.chrome)


def roof(m, material, back, front, w, z, rise, r):
    stations = []
    for a in (0, .29, .63, .92, 1.19, 1.42, pi/2):
        f = 1-cos(a)
        stations.append((z+rise*sin(a), back+.30*f, front-.30*f, w-.28*f, r-.095*f))
    loft(m, material, *stations)
    bead(m, m.dark, .021, deck(z, back, front, w, r))


def windscreen(m, front, low, high, rake, width, trim):
    def project(y, z):
        return front-rake*(z-low), y, z
    pane(m, trim, project, -width, width, low, high, .043)
    m.piping([project(0, low), project(0, high)], .015, m.chrome)
    for side in SIDES:
        m.piping([project(.06*side, high), project(.33*side, high-.124)], .011, m.dark)


def saloon(m, model, body, flowing):
    police = model == 'police'
    taxi = model == 'taxi'
    panel = m.dark if taxi else body
    # The private saloon is the upright kind: a tall, square cabin with a nearly level roof.
    upright = model == 'sedan'
    back = -1.90 if upright else -1.94 if flowing else -1.824
    radius = .27 if upright else .39 if flowing else .229
    loft(m, panel, (.404, -1.85, .552, .615, .204), (.451, -1.969, .63, .708, .202),
         (.635, -2.013, .688, .737, .216), (1.04, back-.033, .68, .738, radius),
         (1.194, back, .646, .725, radius))
    rake = .13 if upright else .395 if flowing else .105
    rear_rake = .20 if upright else .75 if flowing else .16
    # How far the roof stands above the ordinary one.
    tall = .09 if upright else 0
    height = .46+tall
    roof_back = back+height*rear_rake
    roof_front = .646-height*rake
    loft(m, body, (1.179, back, .646, .724, radius), (1.65+tall, roof_back, roof_front, .684+.02*upright, radius))
    bead(m, m.dark, .032, deck(1.18, back, .646, .723, radius))
    bead(m, m.chrome, .011, deck(1.17, back-.028, .674, .752, radius+.028))
    windscreen(m, .657, 1.208, 1.628+tall, rake, .515 if upright or not flowing else .42, m.chrome)
    pane(m, m.dark, lambda y, z: (back-.008+rear_rake*(z-1.18), y, z), -.36, .36, 1.26, 1.585+.7*tall, .08)
    for side in SIDES:
        def project(x, z):
            return x, side*(.736-(.045 if upright else .085)*(z-1.179)), z
        # Two doors and a quarter-light. Draw in the back edge of the last light.
        for a, b, lean in ((-.242, .507, -rake), (-1.023, -.342, -.075),
                           ((-1.63 if upright or not flowing else -1.571), -1.119, rear_rake)):
            def window(x, z):
                amount = (x-a)/(b-a)
                if lean > 0:
                    amount = 1-amount
                return project(x+lean*(z-1.205)*amount, z)
            pane(m, m.dark, window, a, b, 1.241, 1.59+.8*tall, .061)
        for x in (-1.071, -.292, .51):
            m.piping([(x-.027, side*.715, .478), (x, side*.741, .746),
                      (x, side*.741, 1.043), (x, side*.73, 1.17)], .006, m.dark)
        for sign in SIDES:
            handle(m, -.292+.087*sign, side, .743, 1.053 if model != 'taxi' else .92, sign)
        m.piping([(.566, side*.663, 1.23), (.598, side*.819, 1.369)], .012, m.chrome)
        m.disc((.598, side*.819, 1.369), .059, .03, m.chrome, 'x')
        if police:
            # A nickel star on the navy door, without a white panel.
            m.disc((.096, side*.741, .846), .176, .024, m.dark)
            star = []
            for i in range(10):
                angle = i*tau/10
                r = .158 if i%2 == 0 else .073
                star.append((.096+r*sin(angle), .846+r*cos(angle)))
            shell(m, m.chrome, [[(x, side*y, z) for x, z in star] for y in (.75, .768)])
    if not flowing:
        visor = m.block((.702, 0, 1.642), (.226, 1.286, .039), body, .019)
        visor.rotation_euler.y = .143
    # Painted with the body, so the car reads as one piece from above.
    roof(m, body, roof_back-.082, roof_front+.108, .732, 1.638+tall, .15 if upright else .197, radius)
    wheel(m, body, -2.106, 0, .808, -1, False, rear=True)
    if taxi:
        m.taxi_fittings(-.535, 2.44, body)


def convertible(m, body, flowing, white):
    # A long two-seat cowl. The aft deck rolls down towards the luggage rack.
    taper = .61 if flowing else .365
    loft(m, body, (.415, -1.915, .22, .58, .29), (.516, -2.126, .306, .708, taper),
         (.78, -2.165, .345, .752, taper), (1.01, -2.102, .342, .745, taper),
         (1.159, -1.906, .311, .712, taper), (1.225, -1.63, .297, .692, .32),
         (1.247, -1.256, .26, .634, .197))
    bead(m, m.chrome, .014, deck(1.16, -1.91, .317, .715, taper))
    m.block((-.473, 0, 1.234), (1.227, 1.226, .054), m.dark)
    m.block((-.846, 0, 1.281), (.236, 1.148, .174), m.canvas, .085)
    rake = .64 if flowing else .32
    windscreen(m, .139, 1.239, 1.65, rake, .625, m.chrome)
    back = -1.365 if flowing else -1.283
    brow = .139-.411*rake
    hood = m.canvas if flowing else m.ivory
    seam = m.ivory if flowing else m.canvas
    # A canvas curtain with a small glass light, open at the sides.
    loft(m, hood, (1.222, back, back+.377, .68, .132), (1.649, back+.125, back+.613, .646, .112))
    pane(m, seam, lambda y, z: (back-.012+.293*(z-1.222), y, z), -.418, .418, 1.315, 1.545, .062)
    rise = .148 if flowing else .131
    roof(m, hood, back+.074, brow+.077, .688, 1.647, rise, .179)
    for x in (back+.514, brow-.341):
        bow = [(.408+.28*cos(i*pi/24), 1.65+rise*sin(i*pi/24)) for i in range(13)]
        m.piping([(x, y, z) for y, z in bow] + [(x, -y, z) for y, z in reversed(bow)], .011, seam)
    for side in SIDES:
        m.piping([(back+.371, side*.68, 1.235), (back+.61, side*.644, 1.642),
                  (brow, side*.651, 1.647)], .017, seam)
        m.piping([(.14, side*.634, 1.237), (brow, side*.634, 1.655)], .022, m.chrome)
        m.piping([(-.891, side*.713, 1.15), (-.866, side*.754, .857),
                  (-.832, side*.74, .599), (.117, side*.74, .599)], .008, m.dark)
        handle(m, -.745, side, .745, 1.037, 1)
        wheel(m, body, .628, side*.794, .858, side, white)
        m.piping([(.495, side*.65, 1.174), (.628, side*.778, 1.276),
                  (.628, side*.864, 1.22)], .021, m.chrome)
        m.disc((.628, side*.774, 1.313), .074, .039, m.chrome, 'x')
        if flowing:
            # Hinged landau iron on the folded edge of the hood.
            m.piping([(back+.139, side*.676, 1.301), (back+.268, side*.671, 1.438),
                      (back+.204, side*.663, 1.518), (back+.377, side*.654, 1.608)], .014, m.chrome)
            m.disc((back+.268, side*.679, 1.438), .029, .022, m.chrome)
            for i in range(3):
                x = -.62-i*.09
                m.piping([(x, side*.718, .716), (x-.039, side*.817, .658),
                          (x-.16, side*.87, .431)], .024, m.chrome)
        else:
            for i in range(2):
                m.piping([(-1.654, side*(.32+i*.11), 1.221), (-1.856, side*(.32+i*.11), 1.167),
                          (-2.031, side*(.32+i*.11), 1.049)], .013, m.chrome)


def panel_van(m, body, flowing):
    band = m.dark if sum(body['rgb']) > 1.3 else m.ivory
    tail = -2.824
    loft(m, body, (.387, -2.661, .566, .651, .164), (.484, -2.778, .631, .731, .175),
         (.927, tail, .659, .782, .216), (1.194, tail, .626, .78, .216))
    rake = .32 if flowing else .148
    top = 1.754 if flowing else 1.831
    nose = .626-rake*(top-1.194)
    loft(m, body, (1.187, tail, .626, .78, .216), (top, tail, nose, .745, .238))
    windscreen(m, .636, 1.223, top-.058, rake, .562, m.dark)
    bead(m, band, .024, deck(1.197, tail, .626, .78, .219))
    if flowing:
        # Raised express roof, with the front of the dome tucked behind the cab.
        roof(m, band, -.648, nose+.128, .779, top, .143, .145)
        loft(m, body, (1.716, tail, -.34, .753, .232), (1.824, tail, -.367, .776, .272))
        roof(m, body, tail-.012, -.312, .793, 1.823, .347, .325)
    else:
        # Through roof and overhanging peak above the screen.
        roof(m, body, tail-.017, nose+.061, .789, top, .339, .27)
        peak = m.block((nose+.108, 0, top-.007), (.233, 1.4, .048), band, .023)
        peak.rotation_euler.y = .155
    for side in SIDES:
        def project(x, z):
            y = .79-.035*(z-1.194)/(top-1.194)
            return x-rake*(z-1.194)*(x+.363)/.823, side*y, z
        pane(m, m.dark, project, -.34, .46, 1.272, top-.094, .067)
        for x in (-.448, .479):
            m.piping([(x, side*.735, .523), (x, side*.782, .93), (x, side*.784, 1.194)], .008, m.dark)
        handle(m, -.286, side, .787, 1.087, 1)
        for z in (.606, 1.053):
            m.block((.475, side*.776, z), (.042, .039, .094), m.chrome, .014)
        # Letter-free sign panel with a contrasting coach line.
        def flank(x, z):
            return x, side*(.794-.035*(z-1.194)/(top-1.194)), z
        if flowing:
            panel = [flank(x, z) for x, z in outline(-2.669, -.501, 1.257, 1.714, .205)]
            bead(m, band, .016, panel)
            for i in range(3):
                m.piping([flank(-2.54, 1.434+i*.065), flank(-.65-i*.24, 1.434+i*.065)], .019, band)
        else:
            panel = [flank(x, z) for x, z in outline(-2.625, -.489, 1.296, 1.716, .083)]
            bead(m, body, .024, panel)
            m.block((-1.562, side*.783, 1.357), (2.091, .027, .074), band, .013)
            m.piping([flank(-2.602, 1.435), flank(-.524, 1.435)], .01, band)
        # Twin doors at the rear, outside hinges and a central catch.
        door = [(tail-.008, side*y, z) for y, z in outline(.012, .575, .65, 1.761, .062)]
        bead(m, m.dark, .011, door)
        for z in (.823, 1.564):
            m.block((tail-.014, side*.552, z), (.038, .119, .042), m.chrome, .013)
    m.block((tail-.038, 0, 1.158), (.063, .238, .052), m.chrome)
    m.disc((-2.41, 0, .304), .385, .16, m.rubber, 'z')


def truck(m, model, body, flowing):
    # A short domed cab with a separate load bed.
    rake = .31 if flowing else .14
    nose = .625-rake*.55
    loft(m, body, (.394, -.475, .537, .655, .14), (.55, -.545, .629, .742, .19),
         (.958, -.572, .664, .785, .197), (1.212, -.56, .625, .765, .181),
         (1.762, -.535, nose, .696, .15))
    bead(m, m.chrome, .017, deck(1.212, -.56, .625, .767, .181))
    roof(m, body, -.613, nose+.112, .752, 1.752, .183, .173)
    windscreen(m, .626, 1.257, 1.704, rake, .525, m.dark)
    pane(m, m.dark, lambda y, z: (-.568+.045*(z-1.212), y, z), -.41, .41, 1.306, 1.643, .078)
    for side in SIDES:
        def project(x, z):
            return x-rake*(z-1.212)*(x+.376)/.809, side*(.778-.126*(z-1.212)), z
        pane(m, m.dark, project, -.376, .433, 1.279, 1.697, .073)
        for x in (-.408, .452):
            m.piping([(x, side*.733, .55), (x, side*.786, .958), (x, side*.765, 1.211)], .009, m.dark)
        handle(m, -.308, side, .779, 1.108, 1)

    # Rolled shoulders around the oak floor, with the arches proud of the sides.
    loft(m, body, (.503, -2.67, -.65, .58, .096), (.688, -2.763, -.598, .66, .098),
         (.827, -2.763, -.598, .665, .089))
    for n in range(-3, 4):
        m.block((-1.675, n*.18, .847), (1.98, .171, .044), m.timber, .01)
    for side in SIDES:
        y = side*.665
        m.block((-1.69, y, .958), (2.156, .085, .377), body, .041)
        m.piping([(-2.788, y, 1.15), (-.59, y, 1.15)], .036, m.timber)
        for x in (-2.596, -.761):
            m.block((x, side*.711, .95), (.071, .044, .407), body, .021)
    for x in (-2.727, -.637):
        m.block((x, 0, .977), (.09, 1.326, .366), body, .042)
    bead(m, body, .022, [(-2.78, y, z) for y, z in outline(-.544, .544, .852, 1.087, .062)])
    if model == 'crates':
        m.crates_load()
    elif model == 'delivery':
        # An army-green tilt stretched over three bowed hoops, tucked inside the rails.
        tilt = m.paint('Waxed tilt', (.165, .158, .052), 0, .85)
        def hoop(x, h):
            return [(x, y, z) for y, z in outline(-.66, .66, 1.06, h, .363)]
        shell(m, tilt, [hoop(x, h) for x, h in
                            ((-2.742, 1.858), (-2.586, 1.931), (-2.141, 1.889), (-1.688, 1.931),
                             (-1.243, 1.889), (-.798, 1.931), (-.623, 1.858))])
        for x in (-2.586, -1.688, -.798):
            bead(m, m.timber, .026, hoop(x, 1.931))


def streetcar(m, body):
    """Double-ended street car. The positive end carries the headlamp."""
    box = m.block
    oak = m.paint('Varnished doors', (.40, .10, .033))
    sash = m.paint('Upper lights', (.16, .28, .33), .2, .28)
    gold = m.paint('Coach lining', (.93, .52, .12), .22)
    belt = m.paint('Window belt', (.40, .095, .034), .1, .42)
    slate = m.paint('Slate roof', (.075, .055, .042), .15, .6)
    # Rounded vestibules, a red-brown skirt and a lighter belt of the same round the windows.
    box((0, 0, .34), (6.10, 1.74, .20), m.dark)
    loft(m, body, (.39, -3.06, 3.06, .90, .14), (.50, -3.10, 3.10, .99, .16),
         (1.10, -3.10, 3.10, .99, .16))
    loft(m, belt, (1.08, -3.09, 3.09, .97, .16), (1.95, -3.06, 3.06, .95, .16))
    for z, radius in ((.52, .031), (1.08, .048)):
        bead(m, gold, radius, deck(z, -3.10, 3.10, .99, .16))

    for side in SIDES:
        # Seven framed lights, each with a narrow reflecting transom.
        for i in range(-3, 4):
            x = .58*i
            box((x, side*.967, 1.40), (.49, .07, .49), m.glass, .032)
            box((x, side*.957, 1.74), (.48, .07, .13), sash)
        box((0, side*.995, .81), (1.04, .04, .23), gold)
        box((0, side*1.02, .81), (.90, .02, .13), body)
        for end in SIDES:
            # Recessed folding doors above a projecting tread.
            x = end*2.48
            box((x, side*.99, 1.10), (.82, .08, 1.51), oak)
            for dx in (-.19, .19):
                box((x+dx, side*1.035, 1.43), (.28, .04, .64), m.glass)
                box((x+dx, side*1.035, .73), (.25, .04, .43), m.timber)
            box((x, side*1.045, 1.10), (.05, .04, 1.45), m.dark)
            box((x, side, .29), (.91, .30, .12), m.zinc)
            box((end*2.04, side*1.06, 1.05), (.05, .05, 1.2), m.brass)
            for axle in (1.20, 1.83):
                m.disc((end*axle, side*.79, .29), .29, .16, m.dark)
                m.disc((end*axle, side*.88, .29), .16, .04, m.zinc)

        # Three windscreen panes and the roll sign under the eaves.
        for y in (-.54, 0, .54):
            box((side*3.08, y, 1.41), (.06, .46, .54), m.glass)
        box((side*3.09, 0, 1.81), (.12, 1.43, .28), m.dark)
        for y, length in ((-.43, .21), (.17, .72)):
            box((side*3.16, y, 1.81), (.025, length, .095), m.ivory)
        box((side*3.10, 0, .39), (.20, 1.98, .17), m.cast_iron, .04)
        box((side*3.19, 0, .43), (.04, 1.75, .065), m.zinc)
        m.disc((side*3.12, 0, .82), .19, .10, m.brass, 'x')
        m.disc((side*3.18, 0, .82), .14, .04, m.lamp if side > 0 else m.red, 'x')

    # Two curved roof levels with a glazed clerestory between them.
    roof(m, slate, -3.18, 3.18, 1.07, 1.94, .14, .16)
    box((0, 0, 2.12), (4.66, 1.04, .22), m.timber, .08)
    for side in SIDES:
        for i in range(-4, 5):
            box((i*.50, side*.52, 2.13), (.41, .05, .15), m.dark)
    roof(m, slate, -2.39, 2.39, .62, 2.22, .12, .15)
    # A trailing pole with a sprung base and a grooved contact wheel.
    m.disc((.69, 0, 2.40), .23, .12, m.dark, 'z')
    m.piping([(.69, 0, 2.44), (-1.42, 0, 2.99)], .065, m.cast_iron)
    m.piping([(.96, 0, 2.35), (.67, 0, 2.56), (.33, 0, 2.56)], .043, m.brass)
    m.disc((-1.42, 0, 2.99), .12, .16, m.dark)
    m.disc((-1.42, 0, 2.99), .09, .18, m.brass)


def build(m, name, body, design):
    model = m.style_of(name)
    flowing = design == 'B'
    van, roadster = model == 'van', model == 'coupe'
    white = name == 'coupe2'
    painted_wings = model in ('sedan', 'coupe', 'pickup', 'crates')
    underframe(m, body, model in m.TRUCKS, painted_wings, flowing, white)
    bonnet(m, body, .16 if roadster else .607, flowing, roadster)
    if roadster:
        convertible(m, body, flowing, white)
    elif van:
        panel_van(m, body, flowing)
    elif model in m.TRUCKS:
        truck(m, model, body, flowing)
    else:
        saloon(m, model, body, flowing)
