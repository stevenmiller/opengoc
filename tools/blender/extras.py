# SPDX-License-Identifier: GPL-3.0-or-later
"""Quantize optional sprites against the existing street inks, without shifting earlier art."""
from PIL import Image, ImageEnhance


def grade(colours, slots, saturation):
    """Move only these palette entries towards their own luminance."""
    swatch = Image.new('RGB', (len(slots), 1))
    swatch.putdata([colours[i] for i in slots])
    muted = ImageEnhance.Color(swatch).enhance(saturation)
    for x, slot in enumerate(slots):
        colours[slot] = muted.getpixel((x, 0))


def sprite(path, colours, inks, size, frame, *, saturation=1):
    with Image.open(path) as raw:
        if raw.mode != 'RGBA' or raw.size != tuple(3*n for n in size):
            raise ValueError(f'expected supersampled RGBA sprite: {path}')
        image = raw.resize(size, Image.Resampling.LANCZOS)
    mask = image.getchannel('A').point(lambda a: 255 if a >= 112 else 0)
    box = mask.getbbox()
    if not box:
        raise ValueError(f'empty sprite: {path}')
    # Pillow pads the supplied palette with zeroes. Fill every unused slot
    # with the first legal colour and map it back to the same street index.
    slots = list(inks) + [inks[0]]*(256-len(inks))
    palette = Image.new('P', (1, 1))
    palette.putpalette([c for k in slots for c in colours[k]])
    rgb = image.crop(box).convert('RGB')
    if saturation != 1:
        rgb = ImageEnhance.Color(rgb).enhance(saturation)
    indexed = rgb.quantize(palette=palette, dither=Image.Dither.NONE)
    pixels = indexed.point(slots, 'L')
    pixels.paste(0, (0, 0, *pixels.size), mask.crop(box).point(lambda a: 255-a))
    return (*pixels.size, *box[:2], *frame), pixels.tobytes()
