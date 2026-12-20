# SPDX-License-Identifier: GPL-3.0-or-later
"""Cut the separate damage kit and build the optional street effect bank."""
import math
from random import Random
import struct

from PIL import Image, ImageDraw

from . import convert, damage_layout, layout


def indexed(source, name, colours):
    # Map to existing building inks rather than retraining the palette:
    # an intact building must not change when this option is selected.
    size = (layout.WIDTH, damage_layout.height(name))
    path = source / f'{name}.png'
    with Image.open(path) as raw:
        if raw.mode != 'RGBA' or raw.size != tuple(n * layout.SAMPLES for n in size):
            raise ValueError(f'expected a supersampled RGBA damage module: {path}')
        image = raw.resize(size, Image.Resampling.LANCZOS)
    palette = Image.new('P', (1, 1))
    palette.putpalette([value for i in convert.INKS for value in colours[i]])
    pixels = image.convert('RGB').quantize(palette=palette, dither=Image.Dither.NONE)
    pixels = pixels.point(convert.INKS + [0]*(256-len(convert.INKS)), 'L')
    pixels.paste(0, (0, 0, *size), image.getchannel('A').point(lambda a: 255 if a < 128 else 0))
    return pixels


def pieces(source, colours, shapes):
    for name in damage_layout.CUTS:
        image = indexed(source, name, colours)
        variant = indexed(source, name + '-v1', colours) if name.startswith('heap') else None
        for piece, x, y in damage_layout.cells(name):
            # Only isolated wreckage and structural inserts own their whole
            # outline. Facades and ground must still fit the adjoining cuts.
            if name.startswith(('heap', 'wall', 'stub', 'brace', 'deck', 'low-deck', 'half')):
                shapes[piece] = 'full'
            clip = convert.mask(shapes[piece])
            box = (x, y, x+32, y+32)
            pixels = bytes(i & m for i, m in zip(image.crop(box).tobytes(), clip))
            if not any(pixels):
                raise ValueError(f'{name}: empty damage piece {piece}')
            yield piece, 0, pixels
            if variant is not None:
                # Ground silhouettes must match, including antialiased edges.
                other = variant.crop(box).tobytes()
                yield piece, 1, bytes((v or p) if p else 0 for p, v in zip(pixels, other))


def pile(source, colours):
    # Street furniture type 31: debris thrown onto neighbouring pavements.
    image = indexed(source, 'pile', colours)
    box = image.getbbox()
    if not box:
        raise ValueError('empty rubble pile')
    image = image.crop(box)
    return (*image.size, 0, 0, *image.size), image.tobytes()


def overlays(colours):
    # Damage.dat with NO simulation scripts. The marker scripts address one
    # bank of 16 frames. Use the unused high end of the street palette.
    colours[251:256] = [(75, 53, 45), (149, 48, 24), (237, 83, 22), (255, 163, 37), (255, 232, 129)]
    data = bytearray(struct.pack('<IBB', 0, 1, 16))
    rng = Random(412)
    for frame in range(16):
        image = Image.new('L', (48, 56))
        draw = ImageDraw.Draw(image)
        # The marker emits several overlapping bursts. Expand, lift, and
        # split the plume into drifting embers rather than looping it.
        size = 6 + min(frame, 5)*2 - max(0, frame-10)*2
        for i in range(5):
            cx = 24 + (i-2)*size*.37
            cy = 42 - frame*1.3 + rng.uniform(-3, 3)
            height = size*rng.uniform(.85, 1.5)
            for y in range(image.height):
                rise = (cy-y)/height
                if not -.5 < rise < 1:
                    continue
                centre = cx + math.sin(frame+i+y*.34)*rise*4
                for x in range(image.width):
                    radius = (x-centre)/(size*.51)
                    heat = 1 - radius**2 - (rise if rise > 0 else -2*rise)**2
                    heat += rng.uniform(-.12, .12) - max(0, frame-9)*.16
                    if heat > 0:
                        ink = min(255, 251+int(heat*5))
                        image.putpixel((x, y), max(ink, image.getpixel((x, y))))
        for _ in range(14):
            x, y = rng.randrange(4, 44), rng.randrange(2, 40)
            draw.line((x, y, x-1, y+2), fill=rng.choice((253, 254)))
        if frame >= 12:
            for y in range(image.height):
                for x in range(image.width):
                    if (x + 3*y) % 5 < frame-11:
                        image.putpixel((x, y), 0)
        data.extend(struct.pack('<6hI', *image.size, 0, 0, *image.size, 0))
        data.extend(image.tobytes())
    return bytes(data)
