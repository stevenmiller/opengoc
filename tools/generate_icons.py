# SPDX-License-Identifier: GPL-3.0-or-later
"""Put the rendered logo layers together and write every icon file, using Pillow.

Run from the repository root: python tools/generate_icons.py LAYERS
LAYERS is the folder tools/blender/launcher/logo.py wrote (hat.png, ring.png, skyline.png). All of it is
project-owned artwork. Sizes up to 64 pixels use a second, simpler drawing, so the hat still reads in a list.
"""
from pathlib import Path
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ASSETS = Path(__file__).resolve().parents[1] / 'assets'
SIZE = 1024
MIDDLE = SIZE // 2
ICON_SIZES = (16, 24, 32, 48, 64, 128, 256)
SIMPLE_UP_TO = 64


def disc(radius):
    mask = Image.new('L', (2 * SIZE, 2 * SIZE))
    ImageDraw.Draw(mask).ellipse([2 * (MIDDLE - radius)] * 2 + [2 * (MIDDLE + radius)] * 2, fill=255)
    return mask.resize((SIZE, SIZE), Image.Resampling.LANCZOS)


def brighter(picture, factor):
    alpha = picture.getchannel('A')
    picture = picture.convert('RGB').point(lambda v: min(255, int(v * factor)))
    picture.putalpha(alpha)
    return picture


def gold_ring(base, radius, width):
    """A plain rim for the small sizes, light at the top."""
    rim = Image.new('RGB', (1, 3))
    for y, colour in enumerate(((246, 214, 140), (207, 156, 69), (141, 99, 37))):
        rim.putpixel((0, y), colour)
    rim = rim.resize((SIZE, SIZE), Image.Resampling.BILINEAR)
    rim.putalpha(ImageChops.subtract(disc(radius), disc(radius - width)))
    base.alpha_composite(rim)


def place_hat(base, hat, width, middle, shadow_drop, blur, strength, inside):
    hat = hat.crop(hat.getchannel('A').point(lambda v: 255 * (v > 8)).getbbox())
    hat = hat.resize((width, round(hat.height * width / hat.width)), Image.Resampling.LANCZOS)
    x, y = MIDDLE - width // 2, middle - hat.height // 2
    layer = Image.new('RGBA', base.size)
    layer.paste(hat, (x, y))
    shade = Image.new('L', base.size)
    shade.paste(hat.getchannel('A'), (x, y + shadow_drop))
    shade = shade.filter(ImageFilter.GaussianBlur(blur)).point(lambda v: int(v * strength))
    dark = Image.new('RGBA', base.size, (5, 6, 12, 255))
    dark.putalpha(ImageChops.multiply(shade, inside))
    base.alpha_composite(dark)
    base.alpha_composite(layer)


def logo(hat, ring, skyline, simple):
    base = Image.new('RGBA', (SIZE, SIZE))
    inside = disc(478 if simple else 440)
    sky = skyline.copy()
    if simple:
        # nearer and softer, so no window becomes a speck
        sky = sky.filter(ImageFilter.GaussianBlur(5)).resize((1380, 1380), Image.Resampling.LANCZOS)
        sky = sky.crop((178, 70, 178 + SIZE, 70 + SIZE))
    sky.putalpha(inside)
    base.alpha_composite(sky)
    if simple:
        gold_ring(base, 508, 66)
        place_hat(base, brighter(hat, 1.22), 990, 560, 34, 16, .7, disc(442))
    else:
        base.alpha_composite(brighter(ring, 1.45))
        place_hat(base, brighter(hat, 1.1), 890, 602, 46, 26, .75, inside)
    return base


def frames(large, small):
    return {n: (small if n <= SIMPLE_UP_TO else large).resize((n, n), Image.Resampling.LANCZOS) for n in ICON_SIZES}


def blue(picture):
    """The editor's colours: red and blue change places, the drawing stays."""
    r, g, b, a = picture.split()
    return Image.merge('RGBA', (b, g, r, a))


def save_icon(path, pictures):
    largest = max(pictures)
    pictures[largest].save(path, sizes=[(n, n) for n in pictures],
                           append_images=[p for n, p in pictures.items() if n != largest])


def main(folder, assets=ASSETS):
    layers = []
    for name in ('hat', 'ring', 'skyline'):
        with Image.open(Path(folder) / f'{name}.png') as layer:
            if layer.size != (SIZE, SIZE):
                raise SystemExit(f'{name}.png is {layer.size}, expected {SIZE} x {SIZE} (a draft render?)')
            layers.append(layer.convert('RGBA'))
    large, small = logo(*layers, simple=False), logo(*layers, simple=True)
    for n in (256, 512):
        large.resize((n, n), Image.Resampling.LANCZOS).save(assets / f'opengoc-{n}.png', optimize=True)
    pictures = frames(large, small)
    save_icon(assets / 'opengoc.ico', pictures)
    save_icon(assets / 'editor.ico', {n: blue(p) for n, p in pictures.items()})


if __name__ == '__main__':
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
