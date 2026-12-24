# SPDX-License-Identifier: GPL-3.0-or-later
"""Pack the top-down motors and the markers of map_marks.py into the map's own palette. No game art inputs."""
import struct

from PIL import Image, ImageChops, ImageFilter

from ..buildings.overhead_convert import ramp
from ui_art.convert import indexed

GANG = ('red', 'green', 'blue', 'gold')
SPOT = {'red': '#e01818', 'green': '#08c808', 'blue': '#6c9bd2', 'gold': '#fd932c'}
# The live inks of the overlays, from the highest reading to the lowest (0x4EE5B0: a table of eight steps,
# the first and last repeated). Dark is low: a poor or quiet block fills with slate green, a rich one with white.
RAMP = {3: (255, 255, 255), 247: (255, 240, 136), 7: (200, 255, 16),
        4: (120, 255, 0), 8: (0, 208, 0), 124: (44, 104, 88)}
# Rooftop headquarters, plan headquarters, plan sites; then events and civic pictures by frame.
EVENTS = {4: 'cash', 5: 'flames', 6: 'bomb', 7: 'grave'}
CIVIC = {21: 'flag', 22: 'cross', 23: 'badge', 24: 'tools', 25: 'helmet', 26: 'mailbox', 27: 'mask', 28: 'scales',
         29: 'bath', 30: 'handshake', 31: 'dossier', 32: 'easel', 33: 'bolt'}
NAMES = [*EVENTS.values(), *CIVIC.values(), 'question', 'star-dusk', *(f'{kind}-{c}' for kind in ('hq', 'star') for c in GANG)]


def cutout(path, size):
    """One printed picture: average each cell, keep a hard edge, then restore the bite lost to shrinking."""
    with Image.open(path) as raw:
        if raw.mode != 'RGBA' or raw.size != (size*8,)*2:
            raise ValueError(f'expected a {size*8} px RGBA marker: {path}')
        image = raw.convert('RGBa').resize((size, size), Image.Resampling.BOX).convert('RGBA')
    mask = image.getchannel('A').point(lambda a: 255 if a >= 116 else 0)
    # Bleed the colours outwards first so that sharpening never drags in the empty ground.
    ground = Image.new('RGB', image.size)
    ground.paste(image.convert('RGB'), mask=mask)
    spread = ground.filter(ImageFilter.MaxFilter(3))
    spread.paste(ground, mask=mask)
    image = spread.filter(ImageFilter.UnsharpMask(radius=1, percent=45, threshold=2)).convert('RGBA')
    image.putalpha(mask)
    return image


def outlined(image, ink=(4, 4, 4)):
    """A one pixel black contour, as on every picture that lies on a light card."""
    mask = image.getchannel('A')
    grown = mask
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        shifted = Image.new('L', mask.size)
        shifted.paste(mask, (dx, dy))
        grown = ImageChops.lighter(grown, shifted)
    out = Image.new('RGBA', image.size, (*ink, 255))
    out.putalpha(grown)
    out.alpha_composite(image)
    return out


def complete(source):
    return [name for name in ('mark-key.png', *(f'mark-{n}.png' for n in NAMES)) if not (source / name).is_file()]


def pin(source, i):
    """Frame `i` of the marker bank and its offset from the map cell."""
    if i < 4:
        return Image.new('RGBA', (1, 1), SPOT[GANG[i]]), 0
    if i == 8:
        with Image.open(source / 'mark-key.png') as raw:
            image = raw.convert('RGBA').resize((106, 106), Image.Resampling.BOX).crop((39, 0, 67, 106))
        # The bars narrow with the reading, in the live overlay inks.
        for j, rgb in enumerate(RAMP.values()):
            half = 8 - j
            image.paste((*rgb, 255), (14-half, 7+16*j, 14+half, 20+16*j))
        return image, 0
    if i in EVENTS:
        return outlined(cutout(source / f'mark-{EVENTS[i]}.png', 20)), 0
    if i in CIVIC:
        # On the roofs the civic pictures are square black tiles.
        tile = Image.new('RGBA', (20, 20), (2, 2, 2, 255))
        tile.alpha_composite(cutout(source / f'mark-{CIVIC[i]}.png', 20))
        return tile, 0
    if i == 38:
        name = 'question'
    elif i < 17:
        name = 'hq-' + GANG[(i-9) % 4]
    else:
        # The two star sets differ in the blue: deeper on the plan than on the roofs.
        colour = GANG[(i-17) % 4 if i < 34 else (i-34) % 4]
        name = 'star-' + ('dusk' if i == 19 else colour)
    # The plan places its gang marks from a 32 px block.
    return cutout(source / f'mark-{name}.png', 20), 6 if 13 <= i <= 20 else 0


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


def contoured(image):
    """Darken the rim of a small body, most of all on its shaded side, so that it stands off the road."""
    alpha = image.getchannel('A')
    w, h = image.size

    def clear(x, y):
        return not (0 <= x < w and 0 <= y < h) or alpha.getpixel((x, y)) == 0
    out = image.copy()
    for y in range(h):
        for x in range(w):
            if clear(x, y):
                continue
            f = .34 if clear(x+1, y) or clear(x, y+1) else .66 if clear(x-1, y) or clear(x, y-1) else 1
            out.putpixel((x, y), (*(round(v*f) for v in image.getpixel((x, y))[:3]), 255))
    return out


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
    if missing := complete(source):
        raise ValueError(f'incomplete marker kit: render the overhead prefix mark- again ({missing[0]})')
    icons = [pin(source, i) for i in range(39)]
    cars = [vehicle(source / f'traffic-{i:03}.png') for i in range(152)]
    # Fit only after choosing the palette so the optional layout cannot recolour the pins.
    colours = [(255, 0, 255)] * 256
    free = [i for i in range(1, 256) if i not in RAMP]
    # Give the markers their own share: 136 small motors must not mute the gang colours.
    found = ramp([im for im, _ in icons], 170) + ramp([contoured(im) for im in cars], len(free) - 170)
    for slot, colour in [*zip(free, found), *RAMP.items()]:
        colours[slot] = colour
    metrics = traffic_metrics(traffic_layout) if traffic_layout else None
    if metrics:
        cars = [im.resize(row[:2], Image.Resampling.LANCZOS) for im, row in zip(cars, metrics)]
        for im in cars:
            im.putalpha(im.getchannel('A').point(lambda a: 255 if a >= 128 else 0))
    cars = [contoured(im) for im in cars]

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
