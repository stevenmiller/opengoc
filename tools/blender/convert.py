# SPDX-License-Identifier: GPL-3.0-or-later
"""Convert rendered PNGs to existing indexed pack records, retaining their geometry.

Requires Pillow. Street silhouettes remain in street-masks.tsv; actor transparency
is copied from the existing sprite. The PNG alpha is composited over old pixels.
"""
from pathlib import Path
import struct

from PIL import Image


def palette(root):
    lines = (root / 'Graphics' / 'game.pal').read_text(encoding='ascii').splitlines()[3:]
    colours = [tuple(map(int, line.split())) for line in lines]
    if len(colours) != 256:
        raise ValueError('expected a 256-colour palette')
    return colours


def convert(path, size, original, colours, transparent=False):
    image = Image.open(path).convert('RGBA')
    if image.size != (size, size) or len(original) != size * size:
        raise ValueError(f'wrong dimensions: {path}')
    out = bytearray(original)
    cache = {}
    for i, (r, g, b, a) in enumerate(image.getdata()):
        if a == 0 or (transparent and original[i] == 0):
            continue
        old = colours[original[i]]
        rgb = tuple((v * a + old[j] * (255 - a) + 127) // 255 for j, v in enumerate((r, g, b)))
        if rgb not in cache:
            # Index zero is transparency in sprites and must never be introduced.
            cache[rgb] = min(range(1, 256), key=lambda n: sum((colours[n][j] - rgb[j]) ** 2 for j in range(3)))
        out[i] = cache[rgb]
    return bytes(out)


def apply(root, png_dir):
    root, png_dir = Path(root), Path(png_dir)
    colours = palette(root)
    tiles = root / 'Graphics' / ('Map' + ' Graphics')
    roofs = tiles / 'mediumroofs.tyl'
    data = bytearray(roofs.read_bytes())
    for i in range(len(data) // 400):
        start = i * 400
        data[start:start + 400] = convert(png_dir / f'roof{(i // 2) % 3}.png', 20, data[start:start + 400], colours)
    roofs.write_bytes(data)
    street = tiles / 'locations.tyl'
    data = bytearray(street.read_bytes())
    # Approximate material classifications do not identify door/window locations.
    # Retain the original mask and metadata even where the art is a poor match.
    import make_art_pack
    mapping = {'wall_brick': 'wall', 'kerb_or_edge': 'kerb'}
    replacements = {i: mapping[kind] for i, kind in make_art_pack.street_classes().items() if kind in mapping}
    replacements[1397] = 'door'
    cache = {}
    for number, name in replacements.items():
        start = number * 1028
        original = bytes(data[start:start + 1024])
        key = name, original
        if key not in cache:
            cache[key] = convert(png_dir / f'{name}.png', 32, original, colours)
        data[start:start + 1024] = cache[key]
    street.write_bytes(data)
    sprites = root / 'Graphics' / 'PlaceholderVehicles.spr'
    data = bytearray(sprites.read_bytes())
    w, h, _, _, _, _, offset = struct.unpack_from('<hhhhhhI', data, 4)
    if (w, h) != (32, 32):
        raise ValueError('unexpected vehicle sprite size')
    data[offset:offset + 1024] = convert(png_dir / 'car.png', 32, data[offset:offset + 1024], colours, transparent=True)
    sprites.write_bytes(data)
