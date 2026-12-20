# SPDX-License-Identifier: GPL-3.0-or-later
"""Make private comparison plates from car_study.py and an existing vehicle kit.

python tools/blender/vehicles/car_review.py STUDIES VEHICLE_PNGS STREET_PNG OUT --foot X Y

Use a full, strict pack street screenshot. Pick a clear road running down-right
and mark the ground point under the chassis, not the top of the sprite.
"""
import argparse
from functools import lru_cache
from pathlib import Path
import sys

from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from blender.buildings.convert import VEHICLE_INKS
from blender.vehicles import convert, furniture, layout


CARS = {
    'sedan': ('Standard car', 'Four-door saloon', 'Upright cabin, peaked visor', 'Raked back, dark roof'),
    'coupe2': ('Roadster', 'Convertible coupé', 'Ivory hood, open wings', 'Tan hood, swept wings and pipes'),
    'van': ('Panel van', 'Enclosed delivery body', 'One long domed roof', 'Raised dome, separate cab peak'),
}
DESIGNS = ('current', 'A', 'B')
HEADINGS = (8, 6, 4, 10)
PAPER, INK, GOLD = '#f1ebdd', '#152f33', '#deb471'
LINE, MUTED = '#c8c0ad', '#4c615d'


@lru_cache(None)
def font(size, book):
    for name in (('georgia.ttf', 'DejaVuSerif.ttf') if book else ('segoeuib.ttf', 'DejaVuSans-Bold.ttf')):
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            continue
    return ImageFont.load_default(size=size)


def label(sheet, xy, text, size, colour=INK, book=False, anchor='lm'):
    ImageDraw.Draw(sheet).text(xy, text, font=font(size, book), fill=colour, anchor=anchor)


def composite(body, shadow, palette):
    frame = Image.new('RGBA', convert.FRAME)
    for ((w, h, x, y, fw, fh), data), lift in ((shadow, 6), (body, 0)):
        if (fw, fh) != convert.FRAME or not any(data):
            raise ValueError('missing or misframed street sprite')
        layer = Image.frombytes('P', (w, h), data)
        layer.putpalette(palette)
        layer.info['transparency'] = 0
        frame.alpha_composite(layer.convert('RGBA'), (x, y+lift))
    return frame


def sprites(directory, kit):
    # Quantize exactly one whole turntable atlas per design, reserving the
    # building inks. The unstudied paints and headings come from the same kit.
    summer = furniture.has_tree_renders(kit)
    models = layout.CURRENT_MODELS if summer else layout.MODELS
    inks = VEHICLE_INKS[:-len(furniture.GREENS)] if summer else VEHICLE_INKS
    keys = [(name, d) for name in models for d in range(layout.DIRECTIONS)]
    paths = [(directory if name in CARS and d in HEADINGS else kit) / layout.filename(name, d)
             for name, d in keys]
    colours = [(i, i, i) for i in range(256)]
    atlas = convert.indexed_sprites(paths, layout.DIRECTIONS, colours, inks)
    frames = {}
    for (name, d), body in zip(keys, atlas):
        if name not in CARS or d not in HEADINGS:
            continue
        palette = bytes(v for rgb in colours for v in rgb)
        frames[name, d] = composite(body, convert.shadow(d), palette)
    return frames


def plate(width, height, title, note, index, *, final=False):
    sheet = Image.new('RGB', (width, height), PAPER)
    draw = ImageDraw.Draw(sheet)
    draw.rectangle((0, 0, width, 105), INK)
    draw.line((31, 20, 31, 85), GOLD, 3)
    section = 'STREET KIT   B' if final else 'DESIGN STUDIES'
    label(sheet, (52, 29), f'COACHWORK     /     {section}', 15, GOLD)
    label(sheet, (50, 69), title, 39, PAPER, True)
    label(sheet, (width-32, 32), f'PLATE   {index:02d}    /    {4 if final else 3:02d}', 15, GOLD, anchor='rm')
    label(sheet, (width-32, 70), note, 19, PAPER, anchor='rm')
    return sheet


def columns(sheet, width, captions):
    for i, (title, caption) in enumerate(zip(('Current', 'A', 'B'), captions)):
        x = 24+i*width
        draw = ImageDraw.Draw(sheet)
        if i:
            draw.line((x, 124, x, sheet.height-29), LINE)
        label(sheet, (x+18, 148), title, 30, INK, True)
        label(sheet, (x+width-18, 148), caption, 17, MUTED, anchor='rm')
        draw.line((x+18, 177, x+width-18, 177), LINE, 2)
        draw.line((x+18, 177, x+88, 177), GOLD, 3)


def hero(sheet, centre, path, scale):
    # Scale the whole transparent frame. Do not fit the silhouettes individually.
    with Image.open(path) as src:
        image = src.resize((layout.WIDTH*scale, layout.HEIGHT*scale), Image.Resampling.LANCZOS)
    x, y = centre
    sheet.paste(image, (x-image.width//2, y-image.height//2), image)


def overview(root, out):
    width = 454
    sheet = plate(3*width+48, 1210, 'Three cars, two designs each',
                  'Choose A or B separately for each body', 0)
    columns(sheet, width, ('Existing kit', 'Closer to the reference', 'More pronounced curves'))
    for row, (name, (title, *_)) in enumerate(CARS.items()):
        y = 201+row*336
        label(sheet, (42, y), f'0{row+1}    /    {title.upper()}', 16, MUTED)
        for col, design in enumerate(DESIGNS):
            x = 24+width*col+width//2
            hero(sheet, (x+(16 if name == 'van' else 0), y+(174 if name == 'van' else 157)), root/design/f'{name}-hero.png', 4)
        if row < 2:
            ImageDraw.Draw(sheet).line((42, y+307, sheet.width-42, y+307), LINE)
    sheet.save(out/'00-overview.png')


def detail(root, out, name, index, frames, street, foot):
    title, *captions = CARS[name]
    width = 680
    sheet = plate(width*3+48, 1586, title, 'Studio render above  /  Street palette below', index)
    columns(sheet, width, captions)
    for col, design in enumerate(DESIGNS):
        x = 24+width*col
        centre = x+width//2
        hero(sheet, (centre+(21 if name == 'van' else 0), 386), root/design/f'{name}-hero.png', 5)
        for y, text in ((591, '01    /    GAME SIZE'), (755, '02    /    SAME PIXELS AT 3×'),
                        (1341, '03    /    STREET MOCK AT GAME SIZE')):
            label(sheet, (x+18, y), text, 15, MUTED)
            ImageDraw.Draw(sheet).line((x+18, y+19, x+width-18, y+19), LINE)
        for i, d in enumerate(HEADINGS):
            image = frames[design][name, d]
            cx = centre-222+148*i
            sheet.paste(image, (cx-64, 616), image)
            label(sheet, (cx, 720), f'{d:02d}', 14, MUTED, anchor='mm')
            large = image.resize((image.width*3, image.height*3), Image.Resampling.NEAREST)
            cx = centre-162+(i%2)*324
            top = 778+(i//2)*274
            sheet.paste(large, (cx-large.width//2, top), large)
        sx, sy = foot
        half = width//2-18
        mock = street.crop((sx-half, sy-121, sx+half, sy+66))
        car = frames[design][name, 8]
        mock.paste(car, (half-layout.WIDTH//2, 121-layout.GROUND), car)
        sheet.paste(mock, (x+18, 1371))
    sheet.save(out/f'{index:02d}-{title.lower().replace(" ", "-")}.png')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('studies', 'kit', 'street', 'output'):
        parser.add_argument(key, type=Path)
    parser.add_argument('--foot', nargs=2, type=int, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    street = Image.open(args.street).convert('RGB')
    frames = {key: sprites(args.studies/key, args.kit) for key in DESIGNS}
    overview(args.studies, args.output)
    for index, name in enumerate(CARS, 1):
        detail(args.studies, args.output, name, index, frames, street, args.foot)
