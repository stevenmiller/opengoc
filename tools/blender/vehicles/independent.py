# SPDX-License-Identifier: GPL-3.0-or-later
"""Finish the independent street sprites without changing the shared art kit."""
import struct

from PIL import Image, ImageFilter

from . import layout


def blast_ramp(colours):
    """Light the intermediate stops with existing brick, brass and cream inks."""
    from . import fire
    targets = [(47, 24, 19), fire.HEAT[0], (115, 36, 22), fire.HEAT[1],
               (191, 46, 25), fire.HEAT[2], (240, 128, 30), fire.HEAT[3],
               (250, 191, 72), fire.HEAT[4], (255, 235, 185), (250, 250, 250)]
    # Only take intermediate inks that keep the brightness increasing.
    def light(i):
        r, g, b = colours[i]
        return 3*r + 6*g + b

    ramp = []
    for target in targets:
        ink = min(range(2, 256), key=lambda i: sum((a-b)**2 for a, b in zip(target, colours[i])))
        if not ramp or light(ink) > light(ramp[-1]):
            ramp.append(ink)
    return ramp


def finish(tiles):
    from ..buildings import damage_convert
    scale_tram(tiles.parent)
    damage = tiles.parent / 'Damage.dat'
    if damage.exists():
        lines = (tiles / 'street.pal').read_text().splitlines()
        colours = [tuple(map(int, line.split())) for line in lines[3:]]
        damage.write_bytes(damage_convert.overlays(colours, blast_ramp(colours)))


def scale_tram(graphics):
    """Grow the reversible streetcar and its own shadow about the rail contact.

    Aim for one and a half street tiles across and one tile plus the roof
    hardware high. Use the common gate as the scale reference, so the
    opposite views stay registered even with asymmetric transparent edges.
    """
    path = graphics / 'PlaceholderVehicles.spr'
    shadows = graphics / 'vehicle-shadows.tsv'
    if not path.exists() or not shadows.exists():
        return
    starts = dict(map(int, row.split()) for row in shadows.read_text().splitlines())
    if 7 not in starts:
        return
    data = path.read_bytes()
    count, = struct.unpack_from('<I', data)
    header = struct.Struct('<6hI')
    result = bytearray(data[:4 + count * header.size])
    bodies = 7 * layout.DIRECTIONS
    shadow = starts[7]
    for i in range(count):
        pos = 4 + i * header.size
        w, h, x, y, fw, fh, offset = header.unpack_from(data, pos)
        pixels = data[offset:offset + w*h]
        if (0 <= i-bodies < layout.DIRECTIONS or 0 <= i-shadow < layout.DIRECTIONS) and (
                fw, fh) == (layout.WIDTH, layout.HEIGHT):
            # Leave the bottom-centre anchor and the chassis lift in place.
            # Expand the frame upwards so the trolley pole is never clipped.
            is_shadow = shadow <= i < shadow + layout.DIRECTIONS
            sx, sy = 5/4, (5/4 if is_shadow else 4/3)
            x = round(x*sx)
            y = round(layout.TRAM_GROUND + (y-layout.TRAM_GROUND)*sy) + 32
            fw, fh = round(fw*sx), fh+32
            image = Image.frombytes('L', (w, h), pixels)
            w, h = round(w*sx), round(h*sy)
            if is_shadow:
                # Re-stipple at native size. Scaling a checkerboard makes bands.
                image = image.filter(ImageFilter.MaxFilter(3))
            image = image.resize((w, h), Image.Resampling.NEAREST)
            if is_shadow:
                for v in range(h):
                    for u in range((v+x+y) % 2, w, 2):
                        image.putpixel((u, v), 0)
            pixels = image.tobytes()
        header.pack_into(result, pos, w, h, x, y, fw, fh, len(result))
        result.extend(pixels)
    if result != data:
        path.write_bytes(result)
