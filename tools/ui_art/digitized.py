# SPDX-License-Identifier: GPL-3.0-or-later
"""Print the chosen organiser paintings as small indexed photographs."""
from collections import Counter

from PIL import Image, ImageFilter

from . import trio


# Fraction of the final raster, maximum inks per print, ordered screen amplitude.
PRESETS = {'light': (.84, 48, 4), 'medium': (.66, 40, 6), 'strong': (.5, 32, 8)}
SCREEN = ((0, 8, 2, 10), (12, 4, 14, 6), (3, 11, 1, 9), (15, 7, 13, 5))


def swatch(colours):
    palette = Image.new('P', (1, 1))
    palette.putpalette(bytes(c for ink in colours for c in ink))
    return palette


def inks(photo, colours, limit):
    """Keep common shades and distinctive accents from the book, never the key."""
    book = swatch(colours[1:])
    counts = Counter(photo.quantize(palette=book, dither=Image.Dither.NONE).tobytes())
    # Greedy coverage: trade off area against distance to the nearest ink
    # already chosen. Repeated flesh tones shouldn't crowd out a small tie.
    distance = dict.fromkeys(counts, 3 * 255**2)
    chosen = []
    while distance and len(chosen) < limit:
        i = max(distance, key=lambda k: distance[k] * counts[k]**.5)
        if not distance.pop(i):
            break
        chosen.append(i+1)
        r, g, b = colours[i+1]
        for j in distance:
            red, green, blue = colours[j+1]
            distance[j] = min(distance[j], (red-r)**2 + (green-g)**2 + (blue-b)**2)
    return chosen


def print_photo(source, size, colours, strength):
    scale, limit, amplitude = PRESETS[strength]
    small = tuple(max(1, round(n * scale)) for n in size)
    # Average the paper grain before sampling the smaller negative. A little
    # edge contrast on that grid keeps the broad shapes, not the brush hairs.
    large = source.convert('RGB').resize(size, Image.Resampling.LANCZOS, reducing_gap=2)
    large = large.filter(ImageFilter.GaussianBlur(.42))
    large = large.filter(ImageFilter.UnsharpMask(1.3, 62, 12))
    photo = large.resize(small, Image.Resampling.LANCZOS)
    photo = photo.filter(ImageFilter.UnsharpMask(.86, 65, 10))
    # Keep some of the coarse steps but let the smoothed original guide
    # thin features such as the spectacle rims and headline strokes.
    photo = Image.blend(photo.resize(size, Image.Resampling.BICUBIC),
                        photo.resize(size, Image.Resampling.NEAREST), .62)
    photo = Image.blend(photo, large, .16)
    slots = inks(photo, colours, limit)
    # An ordered, neutral screen at the final pitch, independent of neighbours.
    pen = photo.load()
    for y in range(photo.height):
        for x in range(photo.width):
            offset = round((SCREEN[y%4][x%4] - 7.5) * amplitude / 7.5)
            pen[x, y] = tuple(c+offset for c in pen[x, y])
    local = photo.quantize(palette=swatch([colours[i] for i in slots]), dither=Image.Dither.NONE)
    return Image.frombytes('L', size, local.tobytes()).point(slots + [0]*(256-len(slots)))


def help_mark(image, colours, strength):
    """Reduce the paint, not the silhouette. The sprite key is binary."""
    ink = print_photo(image, image.size, colours, strength)
    ink.paste(0, mask=image.getchannel('A').point(lambda a: 255 if a < 128 else 0))
    return ink.tobytes()


def stamp(image, res, file, frame, pixels, colours, tabs, strength):
    """Replace only picture interiors; retain bezels, key holes and offsets."""
    out = Image.frombytes('L', image.size, pixels)
    for tab in (range(1, 5) if frame == 0 else [frame]):
        if tab in (121, 122):
            # Help has a square inset in a separate button, not a strip cell.
            box = (5, 3, 46, 44) if res == '800' else (4, 3, 38, 37)
        else:
            box = trio.tab_box(res, frame, tab=tab, file=file)
        source = tabs.get((file, tab)) or image.crop(box)
        old = out.crop(box)
        insert = print_photo(source, old.size, colours, strength)
        out.paste(insert, box, old.point([0]+[255]*255))
    return out.tobytes()
