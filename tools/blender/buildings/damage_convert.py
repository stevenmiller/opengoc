# SPDX-License-Identifier: GPL-3.0-or-later
"""Cut the separate damage kit and build the optional street effect bank."""
import struct

from PIL import Image

from . import convert, damage_layout, layout
from ..vehicles import fire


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


def overlays(colours, ramp=None):
    # Damage.dat with NO simulation scripts. The marker scripts address one
    # bank of 16 frames, and start several of them close together.
    colours[fire.SOOT:fire.SOOT+5] = fire.HEAT
    data = bytearray(struct.pack('<IBB', 0, 1, 16))
    # The darkest soot is whichever trained ink comes nearest; the last slots of other kits stay out of it.
    burnt = min(range(186, fire.CINDER), key=lambda i: sum((a-b)**2 for a, b in zip(colours[i], (52, 24, 17))))
    swap = [burnt if i == fire.CINDER else i for i in range(256)]
    for image in fire.blast(ramp):
        image = image.point(swap)
        data.extend(struct.pack('<6hI', *image.size, 0, 0, *image.size, 0))
        data.extend(image.tobytes())
    return bytes(data)
