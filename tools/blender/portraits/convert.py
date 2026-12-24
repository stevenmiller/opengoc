# SPDX-License-Identifier: GPL-3.0-or-later
"""Cut the original studio strips into indexed layers for the existing compositor."""
from pathlib import Path
from random import Random

from PIL import Image, ImageChops

from . import layout


SIZES = (80, 64)
STRIPS = {**{f'face-{i}': 6 for i in range(layout.FACES)},
          **dict.fromkeys(('suit', 'dress', 'tie', 'scarf', 'pin', 'hat', 'bonnet'), 8), 'uniform': 2}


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
                    frame = strip.crop((i*n, 0, (i+1)*n, n)).resize((size, size), Image.Resampling.LANCZOS)
                    sheet.paste(frame, (i*size, y))
                    boxes[size, name, i] = (i*size, y, (i+1)*size, y+size)
                y += size
    # The police blue covers few pixels of the whole wardrobe. Count its cells again and again, so that the
    # reduction keeps a real navy instead of the nearest suit.
    votes = 14
    ballot = Image.new('RGB', (sheet.width, sheet.height + votes*max(SIZES)))
    ballot.paste(sheet.convert('RGB'))
    for i in range(votes*ballot.width//max(SIZES)):
        box = boxes[max(SIZES), 'uniform', i % 2]
        ballot.paste(sheet.crop(box).convert('RGB'), (i*max(SIZES) % ballot.width, sheet.height + i*max(SIZES)//ballot.width*max(SIZES)))
    indexed = ballot.quantize(colors=254, dither=Image.Dither.NONE).crop((0, 0, *sheet.size))
    rgb = indexed.getpalette()[:254*3]
    rgb.extend([0] * (254*3 - len(rgb)))
    palette = [(0, 0, 0), *zip(rgb[::3], rgb[1::3], rgb[2::3]), (251, 247, 235)]
    ink = Image.frombytes('L', sheet.size, indexed.tobytes()).point(lambda v: v + 1)
    ink.paste(0, mask=sheet.getchannel('A').point(lambda v: 255 if v < 112 else 0))
    return {key: ink.crop(box) for key, box in boxes.items()}, palette


def backdrop(n):
    """One warm grey studio cloth. A broad spot behind the head fades to sepia."""
    grain = Random(197)
    cloth = Image.new('RGB', (n, n))
    for y in range(n):
        for x in range(n):
            radius = (((x+.5)/n-.46)**2 + ((y+.5)/n-.39)**2)
            shade = min(1, 2.15*radius)
            value = round(187 - 82*shade + grain.uniform(-6, 6))
            cloth.putpixel((x, y), (value, value-12, value-26))
    return cloth


def photo_ground(n, palette):
    """Use existing inks, never the key. Adding a new ramp to the atlas
    would change the colour reduction of the figures and clothes as well.
    """
    swatch = Image.new('P', (1, 1))
    swatch.putpalette(bytes(c for ink in [palette[255], *palette[1:]] for c in ink))
    ground = backdrop(n).quantize(palette=swatch, dither=Image.Dither.NONE)
    return Image.frombytes('L', ground.size, ground.tobytes()).point(lambda v: v or 255)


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
    # A rectangular cut above the temples let a different expression
    # paste its fringe over the selected part. Give the hair the whole
    # forehead and sideburns, right down to the spectacle arms.
    eyes = ImageChops.lighter(mask(13, 54, 50), mask(14, 50, 42))
    core = ImageChops.lighter(eyes, mask(10 if woman else 15, 42, -16))
    hair = ImageChops.invert(core)
    nose = mask(6, 42, 35)
    mouth = mask(10, 35, 26)
    yield ImageChops.multiply(takes[0], core)
    for region, count in [(hair, 4), (eyes, 6), (nose, 2), (mouth, 4)]:
        for frame in takes[:count]:
            yield ImageChops.multiply(frame, region)
    yield ground


def record(image):
    box = image.getbbox() or (0, 0, 1, 1)
    crop = image.crop(box)
    return (*crop.size, *box[:2], *image.size), crop.tobytes()


def replace(root, folder, framed_bank):
    cells, palette = atlas(folder)
    for n in SIZES:
        dest = root / str(n)
        dest.mkdir(parents=True, exist_ok=True)
        empty = Image.new('L', (n, n))
        ground = photo_ground(n, palette)
        for i in range(layout.FACES):
            name = f'face-{i}'
            takes = [cells[n, name, j] for j in range(6)]
            (dest / f'{name}.spr').write_bytes(framed_bank([record(p) for p in parts(takes, layout.female(i), ground)]))
        for i in layout.COSTUMES:
            frames = [cells[(n,) + cell] if cell else empty for cell in layout.costume(i)]
            (dest / f'outfit-{i}.spr').write_bytes(framed_bank([record(p) for p in frames]))
    return palette
