# SPDX-License-Identifier: GPL-3.0-or-later
"""A solid still-life prop. All coordinates are in the desk's picture space."""

from math import cos, sin, tau

from office.props import B, C, G, M, P, mesh, ring


def relief(group, contour, z, depth, material, radius=0.45):
    """An extruded silhouette with a narrow highlight round the edge."""
    count = len(contour)
    vertices = [(x, y, z + lift) for lift in (0, depth) for x, y in contour]
    faces = [tuple(range(count)), tuple(range(2 * count - 1, count - 1, -1))]
    for i in range(count):
        j = (i + 1) % count
        faces.append((i, i + count, j + count, j))
    prop = mesh(group, vertices, faces, material)
    bevel = prop.modifiers.new("Edge wear", "BEVEL")
    bevel.width, bevel.segments, bevel.harden_normals = radius / 100, 3, True


def stocks(g, dark, bright):
    # Rounded walnut panels, with the checking interrupted by a smooth
    # diamond around each screw. The facets catch the light from the lamp.
    panel = G(g, 59.5, 60, 0, -0.312)
    wood = M("532817", 0.45, 0, 0, 86)

    # Bow the wood across its width. The upper shoulder curves below the
    # controls, but the bottom of the stock follows the slant of the heel.
    def surface(x, y):
        return 23.6 - 3.7 * (x / 17) ** 2 - 0.65 * (y / 36) ** 2

    def limits(x):
        return -34 + max(0, abs(x) - 12) ** 2 * 0.19, 35 + x * 0.19 - max(0, abs(x) - 14) ** 2 * 0.27

    vertices, faces = [], []
    for x in range(-17, 18):
        top, bottom = limits(x)
        k = len(vertices)
        for y in (top, top + 0.9, 0, bottom - 0.9, bottom):
            rim = max(0, 1 - min(y - top, bottom - y)) + max(0, abs(x) - 16)
            vertices.append((x, y, surface(x, y) - rim))
        vertices.extend([(x, bottom, 17), (x, top, 17)])
        if x > -17:
            for i in range(7):
                j = (i + 1) % 7
                faces.append((k - 7 + i, k - 7 + j, k + j, k + i))
    faces.extend([tuple(range(6, -1, -1)), tuple(range(k, k + 7))])
    mesh(panel, vertices, faces, wood)
    grain = M("704025", 0.46, 0, 0, 67)
    # One mesh rather than one object per point of the pattern.
    vertices, faces = [], []
    for i in range(-11, 12):
        for j in range(-22, 23):
            x, y = i * 1.25, j * 1.55
            top, bottom = limits(x)
            if (i + j) % 2 or not top + 3 < y < bottom - 3 or abs(x) * 1.55 + abs(abs(y) - 23) < 10:
                continue
            k = len(vertices)
            for dx, dy in ((0, -1.52), (1.22, 0), (0, 1.52), (-1.22, 0)):
                vertices.append((x + dx, y + dy, surface(x + dx, y + dy) - 0.22))
            vertices.append((x, y, surface(x, y) + 0.46))
            faces.extend((k + (s + 1) % 4, k + s, k + 4) for s in range(4))
    mesh(panel, vertices, faces, grain)
    for v in (-23, 23):
        C(panel, 0, v, 22.8, 3.5, 0.9, dark, 0.32)
        C(panel, 0, v, 23.6, 2.65, 0.6, bright, 0.23)
        B(panel, 0, v, 24.1, 4.3, 0.6, 0.4, dark, 0.16, -0.49)


def patina(colour, gloss, metal):
    """Subtle rubbed patches in the blue, distinct from the bright worn edges."""
    mat = M(colour, gloss, metal)
    tree = mat.node_tree
    scale = tree.nodes.new("ShaderNodeVectorMath")
    scale.operation = "MULTIPLY"
    scale.inputs[1].default_value = (1, 6, 2)
    coords = tree.nodes.new("ShaderNodeTexCoord")
    noise = tree.nodes.new("ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value = 21
    noise.inputs["Detail"].default_value = 5
    ramp = tree.nodes.new("ShaderNodeValToRGB")
    low, high = ramp.color_ramp.elements
    low.position, low.color = 0.31, (gloss - 0.08,) * 3 + (1,)
    high.position, high.color = 0.72, (gloss + 0.14,) * 3 + (1,)
    tree.links.new(coords.outputs["Object"], scale.inputs[0])
    tree.links.new(scale.outputs[0], noise.inputs["Vector"])
    tree.links.new(noise.outputs["Fac"], ramp.inputs[0])
    tree.links.new(ramp.outputs[0], tree.nodes["Principled BSDF"].inputs["Roughness"])
    return mat


def sidearm(parent, x, y, angle, scale=1):
    """Early automatic lying on its side, muzzle towards the left."""
    g = G(parent, x, y, 0.3, angle)
    g.scale = (scale,) * 3
    blued = patina("394454", 0.35, 0.79)
    flat = patina("495465", 0.32, 0.75)
    dark = M("11151c", 0.42, 0.63)
    steel = M("83909b", 0.32, 0.78)
    # Raised crown above the flats, scalloped front, lip and sights.
    B(g, -11, -10, 10, 166, 17, 19, blued, 7)
    relief(
        g,
        [(-95, -11), (-92, -14), (69, -14), (72, -12), (72, 6), (-43, 6), (-46, 5), (-49, 2), (-53, 1), (-94, 1)],
        5,
        16,
        flat,
        1.2,
    )
    B(g, -11, -13, 21, 159, 0.6, 0.44, steel, 0.16)
    B(g, -93, -5, 11, 3, 26, 20, blued, 1.3)
    B(g, -95, -9, 11, 2, 15, 16, steel, 0.7)
    B(g, -84, 5, 11, 20, 11, 14, blued, 3)
    relief(g, [(-91, -17), (-89, -20), (-86, -21), (-82, -21), (-79, -19), (-79, -16)], 8, 6, blued)
    relief(g, [(51, -17), (54, -21), (58, -22), (61, -18), (64, -17)], 6, 10, blued)
    for i in range(17):
        u = 42 + i * 1.42
        B(g, u, -4, 21, 0.73, 17.6, 0.45, dark, 0.17)
        B(g, u + 0.44, -4, 21.12, 0.27, 17.1, 0.22, steel, 0.09)
    # Polished, shallow port at the crown and fine edge catches.
    B(g, 2, -17.5, 13, 28, 3.2, 11, dark, 1.45)
    B(g, 2, -17.5, 14, 25, 1.6, 9.6, steel, 0.74)
    P(
        g,
        [(-90, 0.55, 20.25), (-53, 0.55, 20.25), (-49, 1.7, 20.35), (-45, 5, 20.4), (-35, 5.25, 20.4)],
        0.25,
        steel,
    )
    # Lower frame slopes into the shoulder of the guard. The grip is
    # appreciably deeper than the slide and turns out slightly at the heel.
    relief(
        g,
        [
            (-75, 0),
            (-49, 0),
            (-43, 5),
            (72, 5),
            (81, 11),
            (81, 16),
            (68, 19),
            (65, 23),
            (65, 28),
            (70, 39),
            (79, 60),
            (87, 80),
            (94, 95),
            (50, 100),
            (36, 54),
            (34, 50),
            (31, 47),
            (26, 45),
            (14, 44),
            (15, 19),
            (-11, 19),
            (-16, 17),
            (-26, 16),
            (-27, 13),
            (-75, 13),
        ],
        2,
        17,
        blued,
        1,
    )
    B(g, -50, 9, 16, 46, 8, 5, flat, 1.8)
    B(g, -50, 6.2, 18, 44, 0.7, 1, steel, 0.32)
    # Spur, short grip safety and arched backstrap.
    relief(
        g,
        [(68, 0), (76, -4), (82, -9), (88, -11), (92, -10), (92, -8), (85, -6), (80, -1), (78, 6), (70, 7)],
        7,
        9,
        blued,
        0.8,
    )
    for i in range(5):
        B(g, 83 + 1.55 * i, -9.7, 15.82, 0.55, 2, 0.28, steel)
    relief(
        g,
        [
            (64, 12),
            (76, 13),
            (88, 10),
            (92, 10),
            (94, 12),
            (93, 15),
            (80, 18),
            (74, 21),
            (71, 25),
            (71, 31),
            (75, 41),
            (70, 43),
            (64, 26),
        ],
        4,
        13,
        flat,
        0.8,
    )
    # Seat the arched strap against the frame all the way to the heel.
    relief(g, [(68, 40), (74, 39), (79, 51), (84, 65), (94, 95), (88, 95)], 4, 14, flat, 1.2)
    P(g, [(73, 40, 16), (78, 52, 16), (83, 65, 16), (93, 94, 16)], 0.44, steel)
    # Round the front of the bow; the space under the trigger stays open.
    arc = [(-3 + 11 * cos(i * tau / 64), 31 + 12 * sin(i * tau / 64), 11) for i in range(16, 49)]
    P(g, [(27, 43, 11), *arc, (-2, 17, 11)], 1.6, flat)
    P(g, [(25, 44, 12.3), (7, 44, 12.3), (-4, 44, 12.3), (-8, 43, 12.3)], 0.36, steel)
    relief(
        g, [(4, 18), (15, 18), (20, 43), (4, 43), (7, 40), (9, 36), (10, 31), (9, 26), (7, 22)], 7, 9, steel, 0.74
    )
    relief(g, [(12, 18), (22, 17), (34, 39), (32, 45), (11, 44)], 4, 14, blued, 1)
    # The slide stop, magazine release, safety lever and pins are raised
    # reliefs. Keep the silhouettes readable at native menu resolution.
    relief(g, [(-11, 7), (15, 7), (16, 10), (13, 14), (-10, 14), (-13, 12)], 18, 3.7, flat)
    C(g, -9, 10, 21.5, 3.6, 1.2, steel, 0.5)
    B(g, 8, 10, 22, 14, 4, 3, steel, 1)
    for v in range(3):
        B(g, 8, 8.7 + v * 1.35, 23.47, 12, 0.45, 0.28, dark)
    B(g, 34, 15, 20, 35, 2.8, 3, flat, 0.85)
    relief(g, [(48, 10), (64, 9), (66, 14), (61, 19), (56, 19), (54, 14), (47, 13)], 18.5, 3, blued)
    B(g, 54, 11, 22, 16, 3.7, 3, steel, 1.2)
    for u, v, r in ((21, 26, 4.2), (40, 9, 1.25), (64, 18, 1.6), (74, 68, 1.6)):
        C(g, u, v, 18.6, r, 2.9, steel, 0.5)
        ring(g, u, v, 21.32, r * 0.78, 0.32, dark)
    # Butt plate and the little loop visible beyond the heel.
    B(g, 70.5, 97.6, 10, 48, 2, 17, flat, 0.58, -0.113)
    P(g, [(84, 95, 10), (85, 100, 10), (87, 102, 10), (89, 101, 10), (89, 95, 10)], 1, steel)
    stocks(g, dark, steel)
    return g
