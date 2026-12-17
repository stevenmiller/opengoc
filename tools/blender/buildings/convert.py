# SPDX-License-Identifier: GPL-3.0-or-later
"""Project each street cell into its module, then clip to the pack's own shapes."""
from PIL import Image

from . import layout
from ..vehicles import convert as street

# Split the vehicle atlas allocation only when both options are requested.
VEHICLE_INKS, INKS = street.INKS[:-64], street.INKS[-64:]


def mask(shape):
    # The subset of formats::street_masks::Shape used by these modules.
    if shape == 'empty':
        return bytes(1024)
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


# Leave room above the ridge for the staggered gable join. The actual
# pitched silhouette comes from the render, not a filled stone corner.
NAVE = {1269: 'under_right', 1755: 'under_right', 1752: 'under_right', 1753: 'under_right',
        1275: 'full', 1756: 'full', 1757: 'full', 1759: 'full', 1754: 'full',
        1274: 'full', 1280: 'full', 1286: 'full', 1265: 'full', 1270: 'full'}


# Recess just the foot of the gable to the fence line. These three
# staggered cells form a single diagonal; the fourth is the small toe
# below it. The rear wall and roof still run the full repeat distance.
PLINTH = {1299: 'cut_1_32_a', 1305: 'cut_1_32_a', 1306: 'cut_1_32_a', 1310: 'empty'}

# Open up the hall brace (1985/1991), far guardrail and shelter cuts.
# These don't change any shared pavement or approach ground cells.
STATION = dict.fromkeys((1985, 1991, 1433, 1434, 1438, 1968, 1969, 1970, 2015,
                         3056, 3057, 3063, 3088, 3089, 3093), 'full')

# The skyline is not one straight diagonal. Keep the shape as an outer
# limit, then stencil the gaps between the flues from our own render.
TOWER = dict.fromkeys((2627, 2628, 2632, 2633, 2637, 2638, 2639), 'full')
SILHOUETTE = {*range(2609, 2617), 2618, 2619, 2620, 2623,
              *range(2625, 2631), *TOWER, *NAVE,
              # The church stands inside its fenced lot: all of its cells are
              # outlines, and the lawn and fence pieces show round them.
              *(piece for module in ('nave', 'steeple') for piece, _, _ in layout.MODULES[module]),
              # The courtyard opens onto the walls already behind the gate.
              *(piece for piece, _, _ in layout.MODULES['gate']),
              # Railings and the ends of the glazed platform shelter.
              1433, 1434, 1436, 1437, 1438, 1443, 1968, 1969, 1970, 1976,
              2005, 2006, 2007, 2009, 2010, 2011, 2015,
              # The hall's back column and brace straddle the street kerb.
              1977, 1983, 1984, 1985, 1989, 1990, 1991, 1995,
              # The approach is an open span over the existing street.
              3056, 3057, 3063, 3071, *range(3075, 3086), 3088, 3089, 3093, 3102}


# The far fence return is drawn after the street furniture. Stop its
# apron at the kerb instead of painting over the foot of a hydrant.
FENCE = {389: 'cut_1_40_b'}


def pieces(source, colours, shapes):
    width = layout.WIDTH
    total = sum(layout.height(module) for _, module, _ in layout.renders())
    atlas = Image.new('RGB', (width, total), (110, 110, 110))
    cells = []
    top = 0
    for name, module, variant in layout.renders():
        height = layout.height(module)
        path = source / f'{name}.png'
        with Image.open(path) as raw:
            if raw.mode != 'RGBA' or raw.size != (width * layout.SAMPLES, height * layout.SAMPLES):
                raise ValueError(f'expected a supersampled RGBA floor: {path}')
            image = raw.resize((width, height), Image.Resampling.LANCZOS)
        # Downsample before splitting so filtering sees both sides of cell edges.
        for piece, x, y in layout.cells(module):
            tile = image.crop((x, y, x+32, y+32))
            clip = mask(shapes[piece])
            alpha = tile.getchannel('A').tobytes()
            if piece in SILHOUETTE:
                clip = bytes(m if a >= 128 else 0 for m, a in zip(clip, alpha))
            # Interior and shared cells must still cover the entire cut.
            elif any(m and a < 112 for m, a in zip(clip, alpha)):
                raise ValueError(f'{path} does not cover street piece {piece}')
            y += top
            atlas.paste(tile, (x, y), Image.frombytes('L', (32, 32), clip))
            cells.append((piece, variant, (x, y, x+32, y+32), clip))
        top += height
    indexed = street.quantize(atlas, colours, INKS)
    for piece, variant, box, visible in cells:
        yield piece, variant, bytes(i & m for i, m in zip(indexed.crop(box).tobytes(), visible))


def replace(tiles, colours, source, shapes):
    shapes = {**shapes, **NAVE, **PLINTH, **STATION, **TOWER, **FENCE}
    path = tiles / 'locations.tyl'
    data = bytearray(path.read_bytes())
    whole = {}
    for piece, variant, pixels in pieces(source, colours, shapes):
        start = 1028 * piece
        if not variant:
            data[start:start+1024] = pixels
            continue
        # Append a fresh ID with the same mask and metadata. Each column
        # in the variant table must refer to the same render for every cell.
        extra = len(data)//1028
        shapes[extra] = shapes[piece]
        data.extend(pixels + data[start+1024:start+1028])
        whole.setdefault(piece, [piece]).append(extra)
    path.write_bytes(data)
    (tiles / 'street-masks.tsv').write_text(
        ''.join(f'{i}\t{shapes.get(i, "empty")}\n' for i in range(len(data)//1028)), encoding='ascii')
    # Open water may still shuffle individual cells. Never mix these
    # with whole-tile groups, even where the masks happen to match.
    groups = {}
    for piece, _, _ in layout.cells('water'):
        groups.setdefault(shapes[piece], []).append(piece)
    with (tiles / 'street-variants.tsv').open('w', encoding='ascii') as out:
        for ids in groups.values():
            print(*ids, sep='\t', file=out)
        for ids in whole.values():
            print('tile', *ids, sep='\t', file=out)
