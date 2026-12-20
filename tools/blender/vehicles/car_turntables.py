# SPDX-License-Identifier: GPL-3.0-or-later
"""Proof the packed car turntables, including the separate shadow bank.

python tools/blender/vehicles/car_turntables.py PACK VEHICLE_PNGS OUT
"""
import argparse
from pathlib import Path
import sys

from PIL import ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from blender.vehicles import car_review as review, convert, layout
from gfx import load_jasc
from ui_art.convert import read_bank


# In paint order; the taxi is the last saloon choice, shown on the service plate.
PLATES = (
    ('Standard car', ('sedan',), ('Jade', 'Black', 'Oxblood', 'Cream', 'Slate blue', 'Pewter')),
    ('Roadster', ('coupe',), ('Scarlet', 'Cream', 'Blue  /  whitewalls', 'Bottle green')),
    ('Panel van', ('van',), ('Sand', 'Forest', 'Claret', 'Blue')),
    ('Police and taxi', ('police', 'taxi'), ('Police  /  navy', 'Taxi  /  yellow')),
)


def packed(pack):
    root = pack / 'Graphics'
    bank = read_bank((root / 'PlaceholderVehicles.spr').read_bytes())
    colours = load_jasc(root / 'Map Graphics/street.pal')
    palette = bytes(v for rgb in colours for v in rgb)
    shadows = dict(tuple(map(int, row.split())) for row in (root / 'vehicle-shadows.tsv').read_text().splitlines())
    variants = {}
    for row in (root / 'vehicle-variants.tsv').read_text().splitlines():
        kind, count, first = map(int, row.split())
        variants[kind] = count, first
    if 13 in variants:
        raise ValueError('unexpected police repaint')
    result = {}
    for kind in (9, 14, 18, 13):
        models = convert.VARIANTS.get(kind, ())
        count, first = variants.get(kind, (0, 0))
        if count != len(models):
            raise ValueError(f'unexpected variant count for type {kind}')
        for k, name in enumerate((convert.TYPES[kind], *models)):
            start = kind * layout.DIRECTIONS if not k else first + (k-1)*layout.DIRECTIONS
            for d in range(layout.DIRECTIONS):
                shadow = bank[shadows[kind]+d]
                if shadow != convert.shadow(d):
                    raise ValueError(f'wrong footprint for type {kind}, heading {d}')
                result[name, d] = review.composite(bank[start+d], shadow, palette)
    return result


def sheets(pack, renders, output):
    frames = packed(pack)
    output.mkdir(parents=True, exist_ok=True)
    for number, (title, bases, paints) in enumerate(PLATES, 1):
        names = [base + (str(k) if k else '') for base in bases for k in range(layout.REPAINTS.get(base, 0)+1)]
        service = 'police' in names
        rows = 159 + len(names)*268
        note = 'Studio view at left    /    Packed sprites and shadows at game size    /    16 headings'
        sheet = review.plate(1600, rows+(115 if service else 16), title, note, number, final=True)
        draw = ImageDraw.Draw(sheet)
        for i, (name, caption) in enumerate(zip(names, paints, strict=True)):
            y = 123+i*268
            draw.line((28, y+267, 1572, y+267), review.LINE)
            draw.line((408, y+16, 408, y+250), review.LINE)
            review.label(sheet, (211, y+26), caption, 21, book=True, anchor='mm')
            review.hero(sheet, (222 if name.startswith('van') else 211, y+157), renders/layout.filename(name, 7), 3)
            for d in range(layout.DIRECTIONS):
                x = 498 + 143*(d%8)
                top = y+4 + 130*(d//8)
                review.label(sheet, (x, top+16), f'{d:02d}', 14, review.MUTED, anchor='mm')
                image = frames.pop((name, d))
                sheet.paste(image, (x-image.width//2, top+29), image)
        if service:
            review.label(sheet, (35, rows+5), 'Police    /    Type 13 has no paint variants. The dark blue body and light door star follow the install.', 19)
            review.label(sheet, (35, rows+45), 'Taxi    /    No distinct taxi was visible in the install. The last type 9 choice always uses yellow over a dark lower body.', 19)
        sheet.save(output / f'{number:02d}-{title.lower().replace(" ", "-")}.png')
    if frames:
        raise ValueError('some packed headings were not shown')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('pack', 'renders', 'output'):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    sheets(args.pack, args.renders, args.output)
