# SPDX-License-Identifier: GPL-3.0-or-later
"""Cut the original studio strips into indexed layers for the existing compositor."""
from pathlib import Path
from random import Random

import numpy as np
from PIL import Image, ImageChops, ImageFilter

from . import brims, cast, layout


SIZES = (80, 64)
STRIPS = {**{f'face-{i}': 6 for i in range(layout.FACES)}, **dict.fromkeys(cast.EXTRAS, 6), **{name: len(cells) for name, cells in layout.WEAR.items()}}
# The studio paper behind the sitter has its own inks, so the figures cannot dirty it.
PAPER = tuple((v, v-2, v-7) for v in (250, 243, 235, 226, 215, 203))
INKS = 254 - len(PAPER)
# The brass camera of the small cards is the one olive thing in the wardrobe. A vote never keeps its colours.
BRASS = ((50, 38, 13), (78, 60, 19), (104, 81, 25), (130, 101, 32), (156, 122, 43))


def reduce(frame, size):
    """One small print. A slight crispening restores lids, brows and lapels, but leaves the outline alone."""
    small = frame.resize((size, size), Image.Resampling.LANCZOS)
    crisp = small.convert('RGB').filter(ImageFilter.UnsharpMask(.9, 55, 2))
    inside = small.getchannel('A').filter(ImageFilter.MinFilter(3)).point(lambda v: 255 if v == 255 else 0)
    result = small.convert('RGB')
    result.paste(crisp, mask=inside)
    result.putalpha(small.getchannel('A'))
    return result


def atlas(folder):
    """One colour reduction for both sizes. Zero is the key; 255 is the card stock."""
    sheet = Image.new('RGBA', (8 * max(SIZES), len(STRIPS) * sum(SIZES)))
    boxes = {}
    y = 0
    for name, count in STRIPS.items():
        path = Path(folder) / (name + '.png')
        with Image.open(path) as strip:
            if strip.width != count * strip.height or strip.mode != 'RGBA':
                raise ValueError(f'{path}: expected {count} square RGBA frames')
            for size in SIZES:
                for i in range(count):
                    n = strip.height
                    sheet.paste(reduce(strip.crop((i*n, 0, (i+1)*n, n)), size), (i*size, y))
                    boxes[size, name, i] = (i*size, y, (i+1)*size, y+size)
                y += size
    # Judge the colours on what is printed. The clear field would spend inks on black.
    seen = sheet.getchannel('A').point(lambda v: 255 if v >= 112 else 0)
    pixels = np.asarray(sheet)[np.asarray(seen) > 0][:, :3]
    # One vote per pixel would give nearly every ink to skin and dark cloth, and a straw hat or a
    # turquoise shirt would print grey. Similar colours share a bin, which votes by its square root.
    _, bins, counts = np.unique((pixels >> 3) @ np.array((1024, 32, 1)), return_inverse=True, return_counts=True)
    means = np.stack([np.bincount(bins, pixels[:, c]) / counts for c in range(3)], 1)
    pixels = np.repeat(np.rint(means).astype('uint8'), np.ceil(counts**.5).astype(int), 0)
    width = 256
    ballot = np.resize(pixels[:1], (-(-len(pixels)//width), width, 3))
    ballot.reshape(-1, 3)[:len(pixels)] = pixels
    ballot = Image.fromarray(ballot)
    drawn = INKS - len(BRASS)
    rgb = ballot.quantize(colors=drawn, dither=Image.Dither.NONE).getpalette()[:drawn*3]
    rgb.extend([0] * (drawn*3 - len(rgb)))
    rgb.extend(v for ink in BRASS for v in ink)
    table = Image.new('P', (1, 1))
    table.putpalette(rgb)
    indexed = sheet.convert('RGB').quantize(palette=table, dither=Image.Dither.NONE)
    palette = [(0, 0, 0), *zip(rgb[::3], rgb[1::3], rgb[2::3]), *PAPER, (251, 247, 235)]
    ink = Image.frombytes('L', sheet.size, indexed.tobytes()).point(lambda v: min(v, INKS-1) + 1)
    ink.paste(0, mask=seen.point(lambda v: 255-v))
    cells = {key: ink.crop(box) for key, box in boxes.items()}
    for garment in filter(layout.hatted, layout.CELLS):
        for size in SIZES:
            key = layout.CELLS[garment]
            field = over(cells[(size,) + key].point(lambda v: 255 if v else 0))
            cells[(size,) + layout.REAR[key]], front = brims.split(cells[(size,) + key], garment)
            front.paste(photo_ground(size), mask=field)
            cells[(size,) + key] = front
    return cells, palette


def over(hat):
    """The field straight above a hat, from its opaque pixels. The hat's sprite prints the studio paper there,
    as the game's own hats do, so no haircut can stick out behind the crown. Shoulders do not count."""
    solid = np.asarray(hat) >= 112
    n = len(solid)
    top = np.where(solid.any(0), solid.argmax(0), 0)
    top[top > n*.42] = 0
    return Image.fromarray(np.where(np.arange(n)[:, None] < top, 255, 0).astype('uint8'))


def backdrop(n):
    """The warm grey cloth of the staff buttons. The cards stand on photo_ground's paper."""
    grain = Random(197)
    cloth = Image.new('RGB', (n, n))
    for y in range(n):
        for x in range(n):
            radius = (((x+.5)/n-.46)**2 + ((y+.5)/n-.39)**2)
            shade = min(1, 2.15*radius)
            value = round(187 - 82*shade + grain.uniform(-6, 6))
            cloth.putpixel((x, y), (value, value-12, value-26))
    return cloth


def photo_ground(n):
    """Bright neutral paper round the head, with a stipple gathering in the lower corners.
    Never the key: the clear colour would show the page through the photograph."""
    grain = Random(197)
    ground = Image.new('L', (n, n))
    for y in range(n):
        for x in range(n):
            u, v = abs((x+.5)/n - .5)*2, (y+.5)/n
            shade = 5.4*max(0, .62*u**2.4 + .5*(v-.25)*u - .1) + grain.uniform(-.75, .75)
            ground.putpixel((x, y), 1 + INKS + min(len(PAPER)-1, max(0, round(shade))))
    return ground


def parts(takes, woman, ground):
    """One head, four hairstyles, six expressions, two noses, four mouths and photo ground.

    Cut all takes at the same landmarks after scaling. Keep the locks beside
    the face in the hair sprite; never cut the spectacle rims with the nose.
    """
    n = takes[0].width
    def mask(radius, top, bottom):
        x, hi = layout.fit(woman, radius, top)
        _, lo = layout.fit(woman, radius, bottom)
        region = Image.new('L', (n, n))
        bounds = (40-x, 80-hi, 40+x, min(80, 80-lo))
        region.paste(255, tuple(round(v*n/80) for v in bounds))
        return region
    # The hair sprite owns the forehead above the highest brow, and the sideburns down to
    # the spectacle arms. A moustache starts right under the nose and a chin beard ends
    # under the jaw, so all of it belongs to the mouth.
    jaw = 10 if woman else 15
    eyes = ImageChops.lighter(mask(13.6, 54 if woman else 56, 50), mask(14, 50, 42))
    core = ImageChops.lighter(eyes, mask(jaw, 42, -16))
    hair = ImageChops.invert(core)
    nose = mask(6.4, 42, 37.4)
    mouth = mask(min(jaw, 10.6), 37.4, 19)
    yield ImageChops.multiply(takes[0], core)
    for region, count in [(hair, 4), (eyes, 6), (nose, 2), (mouth, 4)]:
        for frame in takes[:count]:
            yield ImageChops.multiply(frame, region)
    yield ground


def record(image):
    box = image.getbbox() or (0, 0, 1, 1)
    crop = image.crop(box)
    return (*crop.size, *box[:2], *image.size), crop.tobytes()


def attire(face, seat, hat=False):
    """Everyday clothes for a picture outside the cards, innermost first."""
    if face in cast.DRESSED:
        return ()  # already dressed in their own strip
    if layout.female(face):
        wear, hats = layout.GARMENTS[1][16], layout.GARMENTS[1][8]
        clothes = [wear[seat % len(wear)]]
    else:
        hats = layout.FEDORAS
        clothes = [layout.TIES[seat % len(layout.TIES)], layout.JACKETS[seat % len(layout.JACKETS)]]
    return (*clothes, hats[seat % len(hats)]) if hat else tuple(clothes)


def sitter(folder, face, take, garments=(), size=240):
    """One take from the strips, dressed: the press photographs and the staff keys use it."""
    def cell(name, column):
        with Image.open(Path(folder) / (name + '.png')) as strip:
            n = strip.height
            return strip.crop((column*n, 0, (column+1)*n, n)).convert('RGBA')
    result = cell(f'face-{face}', take % 6)
    for garment in garments:
        layer = cell(*layout.CELLS[garment]).resize(result.size)
        if layout.hatted(garment):
            result.paste((0, 0, 0, 0), mask=over(layer.getchannel('A')))
            behind, layer = brims.split(layer, garment)
            behind.alpha_composite(result)
            result = behind
        result.alpha_composite(layer)
    return result.resize((size, size), Image.Resampling.LANCZOS)


def replace(root, folder, framed_bank):
    cells, palette = atlas(folder)
    for n in SIZES:
        dest = root / str(n)
        dest.mkdir(parents=True, exist_ok=True)
        empty = Image.new('L', (n, n))
        ground = photo_ground(n)
        for i in range(layout.FACES):
            takes = [cells[n, cast.strip(i, n), j] for j in range(6)]
            (dest / f'face-{i}.spr').write_bytes(framed_bank([record(p) for p in parts(takes, layout.female(i), ground)]))
        for i in layout.COSTUMES:
            frames = [cells[(n,) + cell] if cell else empty for cell in layout.costume(i, n)]
            (dest / f'outfit-{i}.spr').write_bytes(framed_bank([record(p) for p in frames]))
    return palette
