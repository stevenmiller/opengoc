# SPDX-License-Identifier: GPL-3.0-or-later
"""Additional street furniture. Sprite type -> name, distinct views, shadow radii.

Class 1 (trees) has a different foot anchor from classes 2 and 3. The tall
frame lets the railway column reach the underside of the elevated track.
"""
FRAME = 192, 160
# Extra room below the bottom-centre anchor for feet projecting towards the viewer.
RENDER = FRAME[0], FRAME[1] + 16
PROPS = {
    1: ('crate-heap', 4, 15, 7),
    2: ('dustbins', 4, 15, 7),
    5: ('bench', 4, 27, 12),
    6: ('coach', 1, 0, 0),
    15: ('engine', 2, 0, 0),
    19: ('cartons', 4, 15, 7),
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
    4: (4, 1.70, 1.98, 5.7),
    30: (4, 1.72, 2.02, 5.10),
    38: (1, 2.30, 2.54, 6.85),
    39: (1, 1.02, 2.12, 6.65),
    40: (1, 3.05, 1.40, 6.20),
}
FORMS = ('linden', 'plane', 'oval', 'vase')
# Four turntables per type. Each type keeps its one season, as the original's
# single picture does: 38 is an autumn tree, 39 and 40 are green. The four
# crown forms give the variety; two autumn crowns are a deeper copper.
PARK_TINTS = {
    38: ('copper', 'rust', 'copper', 'rust'),
    39: ('green', 'green', 'green', 'green'),
    40: ('green', 'green', 'green', 'green'),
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


def grave_shadow(kind, greens):
    """Project the plinth and upright onto the lawn, then soften the edge."""
    from math import cos, sin
    from random import Random
    from PIL import Image, ImageDraw, ImageFilter
    from . import layout

    x, y = foot(kind)
    angle = layout.yaw(0)
    mask = Image.new('L', RENDER)
    draw = ImageDraw.Draw(mask)

    def ground(u, v, height=0):
        # Same upper-left key as the vehicle studio (-5, -3, 7).
        dx = u*cos(angle) - v*sin(angle) + height*5/7
        dy = u*sin(angle) + v*cos(angle) + height*3/7
        return round(x + layout.SCALE*dx), round(y - layout.SCALE*sin(layout.PITCH)*dy)

    # Contact is tight and dark under the low kerb and stone base.
    at = -.39 if kind == 21 else 0
    if kind == 21:
        draw.polygon([ground(u, v) for u, v in
                      ((-.52, -.56), (.52, -.56), (.52, 1.32), (-.52, 1.32))], 235)
    draw.polygon([ground(u, at+v) for u, v in
                  ((-.42, -.25), (.42, -.25), (.42, .25), (-.42, .25))], 255)
    # A broad slab, or a narrow shaft with a transverse arm.
    tip, width = (1.15, .30) if kind == 22 else (1.30, .11)
    draw.polygon([ground(u, at, z) for u, z in
                  ((-width, 0), (width, 0), (width, tip), (-width, tip))], 215)
    if kind != 22:
        draw.line([ground(u, at, .94) for u in (-.34, .34)], 225, width=4)

    # As for park trees, dither both tone and coverage. Older kits
    # without a tree ramp have only the stipple ink for shadows.
    mask = mask.filter(ImageFilter.GaussianBlur(1.45))
    image = Image.new('L', RENDER)
    rng = Random(kind)
    left, top, right, bottom = mask.getbbox()
    for v in range(top, bottom):
        for u in range(left, right):
            weight = mask.getpixel((u, v))/255
            if greens:
                tone = int((1-weight)*3.6 + rng.random())
                if tone < 3:
                    image.putpixel((u, v), greens[tone])
            elif rng.random() < .65*weight:
                image.putpixel((u, v), 24)
    box = image.getbbox()
    cropped = image.crop(box)
    return (*cropped.size, *box[:2], *FRAME), cropped.tobytes()


def shadow(kind, rx, ry, greens=()):
    from PIL import Image
    if kind in (21, 22, 23):
        return grave_shadow(kind, greens)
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
GREENS = ((25, 35, 23), (38, 49, 27), (53, 61, 29), (69, 75, 32),
          (85, 89, 36), (101, 104, 41), (116, 122, 51), (134, 143, 66))


def tree_shadow(kind, colours, inks):
    from random import Random
    from PIL import Image
    from . import layout
    x, y = tree_foot(kind)
    # The round kerb crowns throw a smaller, closer shade than they are wide: the paving shows round it.
    rx = round((TREES[kind][1] if kind in PARK_TINTS else 1.30)*layout.SCALE)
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
    # The last slots are filled by summer_trees, not vehicle paints.
    greens = inks[-len(GREENS):] if summer else ()
    if summer:
        inks = inks[:-len(GREENS)]
    table = []
    for kind, (name, count, rx, ry) in PROPS.items():
        if summer and kind in TREES:
            continue
        views = [sprite(source / layout.filename(name, d), colours, inks, RENDER, FRAME) for d in range(count)]
        table.append(f'{kind}\t{len(records)}\n')
        records.extend([shadow(kind, rx, ry, greens)] * directions)
        for d in range(directions):
            # Train09_reenter sets the opposite facing to 5, not 8.
            index = int(d == 5) if kind == 15 else d % count
            records[kind*directions+d] = views[index]
    return ''.join(table)
