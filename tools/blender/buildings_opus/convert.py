# SPDX-License-Identifier: GPL-3.0-or-later
"""Put the second set of street buildings into an already converted street pack.

Runs after buildings/convert.py and keeps its palette, cell layout, picture numbers and coverage
shapes. A replaced cell may leave more open (a railing, a gable), never cover more than its shape.
"""
from functools import cache
from pathlib import Path

from PIL import Image

from . import looks
from ..buildings import convert as street, layout

RECORD = 1028
# Effects and team marks later repaint four of the accents; a wall must never land on one of those.
INKS = street.INKS + [i for i in street.ACCENTS if not 36 <= i < 40]
stencil = cache(street.mask)


def read_rows(path):
    """Variant rows by their base piece: the flags in front of the numbers, then the numbers."""
    rows = {}
    for line in path.read_text(encoding='ascii').splitlines():
        parts = line.split('\t')
        flags = [p for p in parts if not p.isdigit()]
        ids = [int(p) for p in parts if p.isdigit()]
        rows[ids[0]] = flags, ids
    return rows


def pictures(source, colours, shapes, jobs):
    """Yield (piece, column, 1024 indexed pixels) for each rendered part."""
    slots = INKS
    palette = Image.new('P', (1, 1))
    palette.putpalette([c for i in slots for c in colours[i]])
    for name, part, column in jobs:
        modules = looks.modules(part)
        path = source/f'{name}.png'
        if not path.is_file():
            raise ValueError(f'incomplete kit for --opus-buildings: missing {path.name}')
        image = street.floor_image(path, modules[0])
        indexed = image.convert('RGB').quantize(palette=palette, dither=Image.Dither.NONE)
        indexed = indexed.point(slots + [0]*(256-len(slots)), 'L')
        solid = image.getchannel('A').point(lambda a: 255 if a >= 128 else 0)
        # Several sets of numbers share one crop of the same floor.
        cuts = {}
        for piece, x, y in (cell for module in modules for cell in layout.cells(module)
                            if looks.owner(module, cell[0]) == part):
            key = x, y, shapes[piece]
            if key not in cuts:
                box = x, y, x+32, y+32
                cuts[key] = bytes(i & m & s for i, m, s in zip(
                    indexed.crop(box).tobytes(), stencil(shapes[piece]), solid.crop(box).tobytes()))
            yield piece, column, cuts[key]


def replace(tiles, colours, source):
    tiles, source = Path(tiles), Path(source)
    table, masks = tiles/'street-variants.tsv', tiles/'street-masks.tsv'
    rows = read_rows(table)
    shapes = dict(line.split('\t') for line in masks.read_text(encoding='ascii').splitlines())
    shapes = {int(i): shape for i, shape in shapes.items()}
    data = bytearray((tiles/'locations.tyl').read_bytes())
    columns = {}
    for piece, column, pixels in pictures(source, colours, shapes, looks.renders()):
        columns.setdefault(piece, {})[column] = pixels
    once = {p for part in looks.SINGLE for p, _, _ in layout.cells(part)}
    for piece, cuts in columns.items():
        if piece in once:
            data[RECORD*piece:RECORD*piece+1024] = cuts[0]
            continue
        flags, ids = rows.get(piece, ((), ()))
        if len(ids) != looks.COLUMNS:
            raise ValueError('--opus-buildings needs the complete wall styles and roofs in --building-pngs')
        # Walls already have a picture for every address. Roofs share eight: give each its own.
        used, own = set(), []
        for i in ids:
            if i in used:
                i = len(data)//RECORD
                data.extend(bytes(1024) + data[RECORD*piece+1024:RECORD*piece+RECORD])
                shapes[i] = shapes[piece]
            used.add(i)
            own.append(i)
        base = cuts[0]
        for column, i in enumerate(own):
            # The first picture bounds the outline of the others (street.rs, `cut` rows).
            data[RECORD*i:RECORD*i+1024] = bytes(a if b else 0 for a, b in zip(cuts[column], base))
        rows[piece] = ['cut', 'wall'], own
    (tiles/'locations.tyl').write_bytes(data)
    masks.write_text(''.join(f'{i}\t{shapes[i]}\n' for i in range(len(data)//RECORD)), encoding='ascii')
    table.write_text(''.join('\t'.join((*flags, *map(str, ids))) + '\n' for flags, ids in rows.values()), encoding='ascii')
