# SPDX-License-Identifier: GPL-3.0-or-later
"""Pack the top-down motors and draw small enamel map pins. No game art inputs."""
from math import cos, pi, sin
import struct

from PIL import Image, ImageDraw

from ui_art.convert import indexed, palette

NAVY, INK, GOLD, PAPER = '#203345', '#241c19', '#c98b33', '#fff2cb'
RED, SKY = '#c52729', '#538aaa'
GANG = (RED, '#339045', '#2865d0', '#e99b24')  # the extra player colours use the red source
# Distinct symbols in the game's eight-step overlay table (first and last repeated).
RAMP = {124: (247, 236, 195), 8: (219, 222, 147), 4: (172, 198, 111),
        7: (108, 165, 91), 247: (61, 124, 77), 3: (29, 76, 62)}


def star(x, y, r):
    return [(x+cos(i*pi/5-pi/2)*r*(.49 if i%2 else 1),
             y+sin(i*pi/5-pi/2)*r*(.49 if i%2 else 1)) for i in range(10)]


def symbol(i):
    if i < 4:
        return Image.new('RGBA', (1, 1), GANG[i]), 0
    if i == 8:
        card = Image.new('RGBA', (28, 106), INK)
        d = ImageDraw.Draw(card)
        d.rectangle((1, 1, 26, 104), GOLD, PAPER)
        d.rectangle((3, 3, 24, 102), NAVY)
        for j, rgb in enumerate(RAMP.values()):
            d.rectangle((5, 6+16*j, 22, 20+16*j), rgb)
        return card, 0
    # The plan adds six pixels to the event origin itself. Its business
    # markers, unlike the rooftop's, are positioned from a 32 px block.
    plan = 13 <= i <= 20
    civic = 21 <= i <= 33
    size = 14 if civic else 20
    card = Image.new('RGBA', (20, 20))
    d = ImageDraw.Draw(card)
    gang = GANG[(i-9) % 4] if 9 <= i <= 20 else GANG[(i-34) % 4] if 34 <= i <= 37 else NAVY
    d.ellipse((0, 1, 19, 19), INK)
    d.ellipse((1, 0, 18, 17), gang, GOLD)
    d.arc((2, 1, 17, 16), 195, 328, PAPER)
    if i == 4:  # receipts
        for x, y in ((4, 8), (8, 5)):
            d.ellipse((x, y, x+8, y+8), GOLD, INK)
            d.ellipse((x+1, y+1, x+7, y+6), '#ffcd51', PAPER)
    elif i == 5:
        d.polygon([(4, 11), (6, 6), (8, 8), (10, 2), (15, 10), (13, 15), (6, 15)], '#fc5421')
        d.polygon([(7, 14), (10, 8), (12, 14)], '#ffe161')
    elif i == 6:
        d.ellipse((4, 6, 13, 15), INK, PAPER)
        d.arc((9, 4, 15, 11), 180, 310, GOLD, 2)
        d.line((6, 10, 8, 8), SKY)
        d.polygon(star(15, 4, 4), '#ffb734')
    elif i == 7:
        d.rounded_rectangle((5, 3, 14, 15), radius=4, fill=PAPER)
        d.rectangle((5, 10, 14, 15), PAPER)
        d.line((8, 8, 11, 8), INK)
        d.line((7, 11, 12, 11), GOLD)
        d.line((4, 15, 15, 15), GOLD, 2)
    elif 9 <= i <= 16:
        d.polygon([(3, 9), (9, 3), (16, 9)], PAPER)
        d.rectangle((5, 9, 14, 14), PAPER)
        d.rectangle((8, 10, 11, 14), INK)
        d.line((13, 8, 13, 2), INK)
        d.rectangle((14, 2, 17, 4), GOLD)
    elif 17 <= i <= 20 or 34 <= i <= 37:
        d.polygon(star(10, 10, 8), INK)
        d.polygon(star(9, 9, 7), PAPER)
    elif i == 21:
        d.line((6, 4, 6, 15), PAPER, 2)
        d.polygon([(7, 4), (16, 6), (7, 11)], RED, PAPER)
    elif i == 22:
        d.rectangle((7, 3, 12, 15), PAPER)
        d.rectangle((4, 7, 15, 11), PAPER)
    elif i in (23, 31):
        d.polygon([(4, 5), (10, 3), (15, 5), (14, 12), (10, 16), (5, 12)], GOLD, PAPER)
        d.polygon(star(10, 9, 5), NAVY if i == 23 else RED)
    elif i == 24:
        d.rectangle((4, 6, 15, 13), GOLD, PAPER)
        d.rectangle((7, 4, 12, 6), None, PAPER)
        d.line((4, 9, 15, 9), NAVY)
    elif i == 25:
        d.ellipse((4, 5, 15, 14), RED, PAPER)
        d.rectangle((3, 11, 16, 13), GOLD)
        d.line((9, 4, 9, 11), PAPER, 2)
    elif i == 26:
        d.rectangle((3, 5, 16, 13), PAPER)
        d.line([(3, 5), (10, 11), (16, 5)], GOLD, 2)
    elif i == 27:
        d.polygon([(3, 7), (10, 3), (16, 7)], GOLD)
        for x in (5, 9, 13):
            d.rectangle((x, 8, x+1, 13), PAPER)
        d.line((4, 14, 15, 14), GOLD, 2)
    elif i == 28:
        d.line((10, 3, 10, 15), GOLD, 2)
        d.line((4, 6, 15, 6), PAPER)
        for x in (6, 14):
            d.line((x, 6, x, 10), PAPER)
            d.pieslice((x-3, 7, x+2, 13), 0, 180, GOLD)
    elif i == 29:
        for y in (5, 9, 13):
            d.line([(4, y+1), (7, y-1), (12, y+1), (15, y-1)], PAPER, 2)
    elif i == 30:  # reserved; no current business_icon case
        d.ellipse((6, 6, 13, 13), GOLD, PAPER)
    elif i == 32:
        d.polygon([(3, 5), (10, 7), (16, 5), (16, 13), (10, 15), (3, 13)], PAPER)
        d.line((10, 7, 10, 15), GOLD)
    elif i == 33:
        d.polygon([(11, 2), (5, 10), (9, 10), (8, 16), (15, 7), (11, 7)], '#ffdb54')
    else:  # 38: own business
        d.line([(4, 9), (8, 13), (15, 5)], PAPER, 3)
    return card.resize((size, size), Image.Resampling.LANCZOS), (32 if plan else 20)//2 - size//2


def vehicle(path):
    with Image.open(path) as raw:
        if raw.mode != 'RGBA' or raw.size != (240, 240):
            raise ValueError(f'expected a 240px RGBA top view: {path}')
        image = raw.resize((30, 30), Image.Resampling.LANCZOS)
    mask = image.getchannel('A').point(lambda a: 255 if a >= 112 else 0)
    box = mask.getbbox()
    if not box:
        raise ValueError(f'empty top view: {path}')
    image.putalpha(mask)
    return image.crop(box)


def traffic_metrics(path):
    """Read just the 120 directory entries of a local sprite bank, never the pictures."""
    entry = struct.Struct('<hhhhhh4x')
    with path.open('rb') as stream:
        if stream.read(4) != struct.pack('<I', 120):
            raise ValueError('expected 120 overhead vehicle records')
        directory = stream.read(120 * entry.size)
    if len(directory) != 120 * entry.size:
        raise ValueError('incomplete overhead vehicle directory')
    records = list(entry.iter_unpack(directory))
    if any(not (0 < w <= 64 and 0 < h <= 64) for w, h, *_ in records):
        raise ValueError('invalid overhead vehicle size')
    # Taxi and parcel are alternate looks, not new anchors or headings.
    return records + records[:16] + records[32:48]


def replace(graphics, source, framed_bank, traffic_layout=None):
    icons = [symbol(i) for i in range(39)]
    cars = [vehicle(source / f'traffic-{i:03}.png') for i in range(152)]
    # Fit only after choosing the palette so the optional layout cannot recolour the pins.
    colours = palette([im for im, _ in icons] + cars, {0: (255, 0, 255), **RAMP})
    metrics = traffic_metrics(traffic_layout) if traffic_layout else None
    if metrics:
        cars = [im.resize(row[:2], Image.Resampling.LANCZOS) for im, row in zip(cars, metrics)]

    def record(im, offset=0):
        return ((*im.size, offset, offset, *im.size), indexed(im, colours, True))

    (graphics / 'Headquarters.spr').write_bytes(framed_bank([record(*icon) for icon in icons]))
    motors = [(metrics[i], indexed(im, colours, True)) if metrics else record(im) for i, im in enumerate(cars)]
    (graphics / 'MEDMAP_VEHICLES.spr').write_bytes(framed_bank(motors[:120]))
    # Never use a body which the street kit does not offer on this object.
    table = graphics / 'vehicle-variants.tsv'
    choices = {}
    if table.is_file():
        for line in table.read_text(encoding='ascii').splitlines():
            kind, count, _ = map(int, line.split())
            choices[kind] = count
    if choices.get(9) == 6:
        end = 152 if choices.get(18) == 4 else 136
        (graphics / 'map-traffic.spr').write_bytes(framed_bank(motors[120:end]))
    colours[0] = (0, 0, 0)
    return colours
