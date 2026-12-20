# SPDX-License-Identifier: GPL-3.0-or-later
"""Additional street furniture. Sprite type -> name, distinct views, shadow radii.

Class 1 (trees) has a different foot anchor from classes 2 and 3. The tall
frame lets the railway column reach the underside of the elevated track.
"""
FRAME = 192, 160
# Extra room below the bottom-centre anchor for feet projecting towards the viewer.
RENDER = FRAME[0], FRAME[1] + 16
PROPS = {
    5: ('bench', 4, 27, 12),
    6: ('coach', 1, 0, 0),
    15: ('engine', 2, 0, 0),
    21: ('grave-bed', 1, 14, 7),
    22: ('headstone', 1, 8, 4),
    23: ('cross', 1, 6, 3),
    24: ('rail-post', 2, 13, 6),
    27: ('empties', 4, 12, 6),
    28: ('lamp-trio', 4, 8, 4),
    37: ('bench-short', 4, 24, 11),
    38: ('maple', 1, 47, 21),
    39: ('poplar', 1, 30, 15),
    40: ('elm', 1, 57, 25),
}


# Summer kit. All five types use the tall gate, including the two
# pavement trees. Park trees stand over the tile point; the street pits sit
# left of it to undo the class-1 offset on the kerb.
# Type: (views, crown radius, crown base, tip) in metres.
TREES = {
    4: (4, 1.47, 1.95, 5.7),
    30: (4, 1.55, 1.93, 5.25),
    38: (1, 2.30, 2.54, 6.85),
    39: (1, 1.02, 2.12, 6.65),
    40: (1, 3.05, 1.40, 6.20),
}
FORMS = ('linden', 'plane', 'oval', 'vase')
# Four turntables per type. Stagger the two special tints across species
# so the same tile choice does not always mean the same colour.
PARK_TINTS = {
    38: ('copper', 'green', 'blue', 'green'),
    39: ('blue', 'green', 'copper', 'green'),
    40: ('green', 'green', 'copper', 'blue'),
}


def tree_foot(kind):
    return foot(kind) if kind in (4, 30) else (FRAME[0] // 2, FRAME[1] - 14)


def foot(kind):
    # The engine and coach have different class anchors. Projecting
    # both headings onto the viaduct centreline in the two views gives
    # these lifts (including the midpoint of the one-pixel suspension).
    if kind in (6, 15):
        return FRAME[0]//2, FRAME[1]-(59 if kind == 6 else 55)
    return (FRAME[0] // 2 - 22, FRAME[1] - 10) if kind in TREES else (FRAME[0] // 2, FRAME[1] - 6)


def shadow(kind, rx, ry):
    from PIL import Image
    if not rx:
        # No second train beneath the elevated railway.
        return (1, 1, 0, 0, 1, 1), bytes(1)
    x, y = foot(kind)
    image = Image.new('L', RENDER)
    park = kind in (5, 37, 38, 39, 40)
    feather = 18 if park else 10
    for v in range(-ry, ry+1):
        for u in range(-rx, rx+1):
            if (u+v) % 2 and (u/rx)**2 + (v/ry)**2 < 1 - ((u*3+v*5) % 7)/feather:
                image.putpixel((x+(7 if park else 2)+u, y+v), 24)
    box = image.getbbox()
    cropped = image.crop(box)
    return (*cropped.size, *box[:2], *FRAME), cropped.tobytes()


# Give the foliage a short ramp of its own. Quantizing directly against the
# car paints turns the bright leaf tips to brass and the shade to black.
GREENS = ((24, 36, 24), (36, 51, 28), (48, 65, 31), (61, 79, 35),
          (75, 93, 39), (90, 108, 43), (109, 125, 51), (131, 144, 64))


def tree_shadow(kind, colours, inks):
    from random import Random
    from PIL import Image
    from . import layout
    x, y = tree_foot(kind)
    rx = round(TREES[kind][1]*layout.SCALE)
    ry = round(rx*.46)
    image = Image.new('L', RENDER)
    # Indexed blits have no partial alpha. Fade both the shade and its
    # coverage, jittering single dots so the rim has no regular screen.
    park = kind in PARK_TINTS
    shades = ((25, 31, 25), (46, 58, 30)) if park else ((90, 85, 76), (128, 119, 107))
    dark, light = [min(inks, key=lambda k: sum((a-b)**2 for a, b in zip(colours[k], shade)))
                   for shade in shades]
    rng = Random(kind)
    for v in range(-ry, ry+1):
        for u in range(-rx, rx+1):
            weight = 1 - (u/rx)**2 - (v/ry)**2
            if rng.random() < (1.35 if park else 1.1)*weight:
                ink = dark if rng.random() < (weight if park else weight**2) else light
                image.putpixel((x+rx//8+u, y+v), ink)
    box = image.getbbox()
    cropped = image.crop(box)
    return (*cropped.size, *box[:2], *FRAME), cropped.tobytes()


def has_tree_renders(source):
    # A partial refresh must fail on its missing views, not fall back to
    # the legacy kit just because the first picture is absent.
    from . import layout
    return any((source / layout.filename(f'{kind}-{form}', d)).is_file()
               for kind, (views, *_) in TREES.items() for form in FORMS for d in range(views))


def summer_trees(records, source, colours, inks, directions, *, saturation=1, masonry=()):
    from . import layout
    from ..extras import grade, sprite
    green_slots = inks[-len(GREENS):]
    for k, rgb in zip(green_slots, GREENS):
        colours[k] = rgb
    grade(colours, green_slots, saturation)
    # Copper and blue-green crowns also use shared inks. Match the muted
    # print against the muted ramp and masonry without repainting any cars.
    leaf_inks = [*inks, *masonry]
    shadows, variants = [], []
    for kind, (count, *_) in TREES.items():
        shadows.append(f'{kind}\t{len(records)}\n')
        records.extend([tree_shadow(kind, colours, inks)] * directions)
        variants.append(f'{kind}\t{len(FORMS)-1}\t{len(records)}\n')
        for index, form in enumerate(FORMS):
            views = [sprite(source / layout.filename(f'{kind}-{form}', d), colours, leaf_inks,
                            RENDER, FRAME, saturation=saturation) for d in range(count)]
            turntable = views * (directions // count)
            if index:
                records.extend(turntable)
            else:
                records[kind*directions:(kind+1)*directions] = turntable
    return ''.join(shadows), ''.join(variants)


def replace(records, source, colours, inks, directions, summer=False):
    from . import layout
    from ..extras import sprite
    if not any(source.glob('bench-*.png')):
        return ''
    table = []
    for kind, (name, count, rx, ry) in PROPS.items():
        if summer and kind in TREES:
            continue
        views = [sprite(source / layout.filename(name, d), colours, inks, RENDER, FRAME) for d in range(count)]
        table.append(f'{kind}\t{len(records)}\n')
        records.extend([shadow(kind, rx, ry)] * directions)
        for d in range(directions):
            # Train09_reenter sets the opposite facing to 5, not 8.
            index = int(d == 5) if kind == 15 else d % count
            records[kind*directions+d] = views[index]
    return ''.join(table)
