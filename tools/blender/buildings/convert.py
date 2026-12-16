# SPDX-License-Identifier: GPL-3.0-or-later
"""Project each street cell into its module, then clip to the pack's own shapes."""
from PIL import Image

from . import layout
from ..vehicles import convert as street

# Split the vehicle atlas allocation only when both options are requested.
VEHICLE_INKS, INKS = street.INKS[:-64], street.INKS[-64:]


def mask(shape):
    # The subset of formats::street_masks::Shape used by these modules.
    if shape == 'full':
        return bytes([255]) * 1024
    if shape == 'upper':
        return bytes([255]) * 512 + bytes(512)
    if shape == 'left':
        return (bytes([255]) * 16 + bytes(16)) * 32
    if shape == 'right':
        return (bytes(16) + bytes([255]) * 16) * 32
    if shape == 'lower':
        return bytes(512) + bytes([255]) * 512
    diagonals = {'lower_left': (1, 32, 'b'), 'lower_right': (-1, 63, 'b'),
                 'over_left': (1, 32, 'a'), 'over_right': (-1, 63, 'a'),
                 'under_right': (-1, 31, 'b'), 'upper_right': (-1, 31, 'a')}
    if shape in diagonals:
        return mask('cut_{}_{}_{}'.format(*diagonals[shape]))
    kind, slope, offset, half = shape.split('_')
    if kind != 'cut' or half not in ('a', 'b'):
        raise ValueError(f'unsupported building mask {shape}')
    slope, offset = int(slope), int(offset)
    return bytes(255 if (2*y - slope*x < offset) != (half == 'b') else 0
                 for y in range(32) for x in range(32))


def pieces(source, colours, shapes):
    width = layout.WIDTH
    atlas = Image.new('RGB', (width, sum(map(layout.height, layout.MODULES))), (110, 110, 110))
    cells = []
    top = 0
    for module in layout.MODULES:
        height = layout.height(module)
        path = source / f'{module}.png'
        with Image.open(path) as raw:
            if raw.mode != 'RGBA' or raw.size != (width * layout.SAMPLES, height * layout.SAMPLES):
                raise ValueError(f'expected a supersampled RGBA floor: {path}')
            image = raw.resize((width, height), Image.Resampling.LANCZOS)
        # Downsample before splitting so filtering sees both sides of cell edges.
        for piece, x, y in layout.cells(module):
            tile = image.crop((x, y, x+32, y+32))
            clip = mask(shapes[piece])
            # Treat a hole in the art as an error, not a second smaller mask.
            alpha = tile.getchannel('A').tobytes()
            if any(m and a < 112 for m, a in zip(clip, alpha)):
                raise ValueError(f'{path} does not cover street piece {piece}')
            y += top
            atlas.paste(tile, (x, y), Image.frombytes('L', (32, 32), clip))
            cells.append((piece, (x, y, x+32, y+32), clip))
        top += height
    indexed = street.quantize(atlas, colours, INKS)
    for piece, box, visible in cells:
        yield piece, bytes(i & m for i, m in zip(indexed.crop(box).tobytes(), visible))


def replace(tiles, colours, source, shapes):
    path = tiles / 'locations.tyl'
    data = bytearray(path.read_bytes())
    for piece, pixels in pieces(source, colours, shapes):
        start = 1028 * piece
        data[start:start+1024] = pixels
    path.write_bytes(data)
    # Only open water is interchangeable: quay and bridge cells include
    # masonry, even when their masks are identical to open water.
    groups = {}
    for piece, _, _ in layout.cells('water'):
        groups.setdefault(shapes[piece], []).append(piece)
    (tiles / 'street-variants.tsv').write_text(
        ''.join('\t'.join(map(str, ids)) + '\n' for ids in groups.values()), encoding='ascii')
