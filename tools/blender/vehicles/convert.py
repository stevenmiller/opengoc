# SPDX-License-Identifier: GPL-3.0-or-later
"""Convert the vehicle turntables to cropped, bottom-centre anchored street sprites."""
from math import cos, sin

from PIL import Image, ImageDraw

from . import layout

# Street sprite type IDs, not object classes (docs/systems/vehicles.md).
# Match body anchors across pack and install draws, not atlas ordinals.
# Each tree silhouette has its own type, independent of the camera facing.
# Verified from the strict pack and install draw logs of Scenes 1-3 (bodies of types 8, 9, 14, 16, 17 and 18;
# no police car in these first frames, 13 by the creator's kind in docs/systems/vehicles.md).
TYPES = {0: 'lamp-twin', 3: 'hydrant', 4: 'tree-columnar', 7: 'tram', 8: 'pickup', 9: 'sedan',
         13: 'police', 14: 'coupe', 16: 'crates', 17: 'delivery', 18: 'van',
         26: 'bin', 29: 'lamp', 30: 'tree-round'}
# Further complete turntables of a type, chosen per vehicle by the game from a stable hash of its id (and the
# same one for its shadow, which is shared). The first entry of the plain model is TYPES; one in seven saloons is a taxi.
VARIANTS = {9: ('sedan1', 'sedan2', 'sedan3', 'sedan4', 'sedan5', 'taxi'),
            14: ('coupe1', 'coupe2', 'coupe3'),
            8: ('pickup1', 'pickup2', 'pickup3'),
            16: ('crates1', 'crates2', 'crates3'),
            17: ('delivery1', 'delivery2', 'delivery3'),
            18: ('van1', 'van2', 'van3')}
# Unused by the generator's other banks. Leave the marker and fan inks alone.
INKS = [i for i in range(116, 250) if i not in (160, 179, 192, 210, 220)]
FRAME = (layout.WIDTH, layout.HEIGHT)


def crop(image):
    box = image.getbbox()
    if not box:
        raise ValueError('empty street sprite')
    clipped = image.crop(box)
    return (*clipped.size, *box[:2], *FRAME), clipped.tobytes()


def quantize(atlas, colours, inks):
    """Map an RGB atlas into the caller's reserved slots of the pack palette."""
    indexed = atlas.quantize(colors=len(inks), method=Image.Quantize.MEDIANCUT)
    palette = indexed.getpalette()
    for n, slot in enumerate(inks):
        if 3 * n < len(palette):
            colours[slot] = tuple(palette[n * 3:n * 3 + 3])
    return indexed.point(inks + [0] * (256 - len(inks)), 'L')


def indexed_sprites(paths, columns, colours, inks, also=()):
    # Quantize one atlas so every direction shares the same palette. Filter in
    # premultiplied alpha before reducing the silhouette to a single transparent ink.
    # `also` names larger pictures that are printed later in the same inks: they count towards the palette.
    rows = (len(paths) + columns - 1) // columns
    atlas = Image.new('RGB', (layout.WIDTH * columns, layout.HEIGHT * rows), (110, 110, 110))
    boxes = []
    for i, path in enumerate(paths):
        with Image.open(path) as raw:
            if raw.mode != 'RGBA' or raw.size != tuple(3 * n for n in FRAME):
                raise ValueError(f'expected a supersampled RGBA sprite: {path}')
            image = raw.resize(FRAME, Image.Resampling.LANCZOS)
        xy = (i % columns * layout.WIDTH, i // columns * layout.HEIGHT)
        mask = image.getchannel('A')
        atlas.paste(image, xy, mask)
        boxes.append(((*xy, xy[0] + layout.WIDTH, xy[1] + layout.HEIGHT), mask))
    if also:
        ballot = Image.new('RGB', (atlas.width, atlas.height + layout.HEIGHT*-(-len(also)//columns)), (110, 110, 110))
        ballot.paste(atlas)
        for i, path in enumerate(also):
            with Image.open(path) as raw:
                image = raw.crop(raw.getbbox()).resize((layout.WIDTH, layout.HEIGHT), Image.Resampling.LANCZOS)
            ballot.paste(image, (i % columns*layout.WIDTH, atlas.height + i//columns*layout.HEIGHT), image)
        atlas = ballot
    indexed = quantize(atlas, colours, inks)
    for box, mask in boxes:
        image = indexed.crop(box)
        image.paste(0, (0, 0, *FRAME), mask.point(lambda a: 255 if a < 112 else 0))
        yield crop(image)


def bodies(source, colours, inks=INKS, summer=False):
    models = layout.CURRENT_MODELS if summer else layout.MODELS
    keys = [(model, d) for model in models for d in range(layout.DIRECTIONS)]
    paths = [source / layout.filename(*key) for key in keys]
    # The train rides on the street's inks too: a dozen votes for each of its three pictures.
    train = [p for name in ('coach-00', 'engine-00', 'engine-01') if (p := source / f'{name}.png').exists()]
    return zip(keys, indexed_sprites(paths, layout.DIRECTIONS, colours, inks, train*12))


def shadow(d, tram=False):
    # A short, stippled footprint, projected like the ground plane. The shadow
    # pass anchors below the body (street_draw::anchor), so lift it back up.
    angle = layout.tram_yaw(d) if tram else layout.yaw(d)
    lift = 1 + layout.GROUND - layout.TRAM_GROUND if tram else 6
    outline = []
    for x, y in ((-2, -0.83), (2, -0.83), (2.3, -0.54), (2.3, 0.54),
                 (2, 0.83), (-2, 0.83), (-2.3, 0.54), (-2.3, -0.54)):
        if tram:
            x, y = x * 1.37, y * 1.18
        u = layout.SCALE * (x * cos(angle) - y * sin(angle))
        v = layout.SCALE * (x * sin(angle) + y * cos(angle)) * sin(layout.PITCH)
        outline.append((layout.WIDTH / 2 + 4 + u, layout.GROUND - lift + 2 - v))
    image = Image.new('L', FRAME)
    ImageDraw.Draw(image).polygon(outline, fill=24)
    return stipple(image)


def stipple(image):
    for y in range(image.height):
        for x in range(y % 2, image.width, 2):
            image.putpixel((x, y), 0)
    return crop(image)


def prop_shadow(model, soft=False):
    (x, y), (rx, ry) = layout.PROPS[model]
    image = Image.new('L', FRAME)
    # Fade from half coverage under the foot to scattered dots at the edge.
    # The checkerboard alone leaves a hard black ring around the tree grate.
    for v in range(-ry, ry + 1):
        for u in range(-rx, rx + 1):
            distance = (u / rx) ** 2 + (v / ry) ** 2
            if soft:
                # A light, irregular shadow rather than a dense square at the grate.
                if (3*u + v*7 + 2*u*v) % 17 < 5*(1-distance):
                    image.putpixel((x + 2 + u, y + v), 24)
            elif (u + v) % 2 and distance < 1 - ((u * 3 + v * 5) % 7) / 10:
                image.putpixel((x + 2 + u, y + v), 24)
    return crop(image)


def crowns(records, source, colours, inks):
    """Four views per tree, like the original furniture turntable."""
    from ..extras import sprite
    row = f'30\t{len(layout.CROWNS)}\t{len(records)}\n'
    for model in layout.CROWNS:
        views = [sprite(source / layout.filename(model, d), colours, inks, FRAME, FRAME) for d in range(4)]
        records.extend(views * (layout.DIRECTIONS // 4))
    return row


def replace(records, colours, source, directions, inks=INKS, summer=False):
    if directions != layout.DIRECTIONS:
        raise ValueError('vehicle direction count differs from turntable')
    trees = not summer and any(source.glob('tree-round-v*.png'))
    sprites = dict(bodies(source, colours, inks, summer))
    start = len(records)
    records.extend(shadow(d) for d in range(directions))
    table = []
    for kind, model in TYPES.items():
        if summer and model not in layout.CURRENT_MODELS:
            continue
        first = start
        if model == 'tram':
            first = len(records)
            records.extend(shadow(d, tram=True) for d in range(directions))
        elif model in layout.PROPS:
            first = len(records)
            records.extend([prop_shadow(model, trees and kind == 30)] * directions)
        table.append(f'{kind}\t{first}\n')
        for d in range(directions):
            records[kind * directions + d] = sprites[model, d]
    # Appended after the shadows, so every plain index stays where the flat pack has it.
    variants = []
    for kind, models in VARIANTS.items():
        variants.append(f'{kind}\t{len(models)}\t{len(records)}\n')
        records.extend(sprites[model, d] for model in models for d in range(directions))
    if trees:
        variants.append(crowns(records, source, colours, inks))
    return ''.join(table), ''.join(variants)
