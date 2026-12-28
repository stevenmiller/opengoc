# SPDX-License-Identifier: GPL-3.0-or-later
"""Optional pointer kit: sprites share cursor.pal, each loading still has its own palette."""
from pathlib import Path

from PIL import Image

from .convert import BOOK_KEY, bmp, indexed, palette, read_bank

# Our canvases and anchors, relative to the mouse pixel. Only the software pointer
# and pocket watch ranges belong here, not the window corners interleaved with them.
POINTERS = {
    8: (14, 20, 0, 0), 9: (21, 21, -3, 0),
    10: (17, 17, -8, -8), 11: (21, 21, -10, -10),
    12: (21, 9, -10, -4), 13: (9, 21, -4, -10),
    14: (15, 15, -7, -7), 15: (15, 15, -7, -7),
    19: (21, 17, -10, -8), 20: (22, 21, 0, 0),
    21: (26, 26, 0, 0), 22: (26, 26, 0, 0),
    23: (34, 24, -4, 0), 24: (26, 26, 0, 0),
    **dict.fromkeys(range(25, 37), (39, 47, 0, 0)),
}
DOTS = [(6, 6)] * 7 + [(4, 4)] * 16
WIDTHS = (640, 800, 1024)


def replace(graphics, source, framed_bank):
    def load(name, size):
        path = Path(source) / f'{name}.png'
        with Image.open(path) as im:
            if name == 'pointer-23' and im.size == (26, 26):
                # Older kits have a square trail with the tip in its first column.
                return im.convert('RGBA')
            if im.size != size:
                raise ValueError(f'{path}: expected {size}, got {im.size}')
            return im.convert('RGBA')

    pointers = {i: load(f'pointer-{i}', spec[:2]) for i, spec in POINTERS.items()}
    markers = [load(f'dot-{i}', size) for i, size in enumerate(DOTS)]
    colours = palette([*pointers.values(), *markers], {0: BOOK_KEY})

    def sprite(image, x=0, y=0):
        return (*image.size, x, y, *image.size), indexed(image, colours, True)

    path = graphics / 'Sprites.spr'
    frames = read_bank(path.read_bytes())
    for i, image in pointers.items():
        x, y = POINTERS[i][2:]
        if i == 23 and image.width == 26:
            x = 0
        frames[i] = sprite(image, x, y)
    path.write_bytes(framed_bank(frames))
    (graphics / 'Dots.spr').write_bytes(framed_bank([sprite(image) for image in markers]))
    for subject in ('Loading', 'Prison'):
        for w in WIDTHS:
            name = f'{subject}{w}'
            picture = load(name, (w, w * 3 // 4))
            if picture.getchannel('A').getextrema() != (255, 255):
                raise ValueError(f'{name} must be opaque')
            # Full-screen stills have no transparent key. Keep all 256 colours,
            # including rare lamp highlights, and diffuse the gradients in the shadows.
            rgb = picture.convert('RGB')
            table = rgb.quantize(colors=256, method=Image.Quantize.MAXCOVERAGE, kmeans=1)
            reduced = rgb.quantize(palette=table, dither=Image.Dither.FLOYDSTEINBERG)
            values = reduced.getpalette()
            pal = list(zip(values[::3], values[1::3], values[2::3]))
            pal.extend([(0, 0, 0)] * (256 - len(pal)))
            data = bmp(*picture.size, pal, reduced.tobytes())
            (graphics / f'{name}.bmp').write_bytes(data)
    return colours
