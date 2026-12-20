# SPDX-License-Identifier: GPL-3.0-or-later
"""Finish the standalone accountant study with the generated book's actual palette.

python tools/blender/portraits/tab_print.py OUT PACK
"""
from pathlib import Path
from random import Random
import sys

from PIL import Image, ImageFilter


def print_tab(master, size, palette, mask=None, plain=None):
    """Resample first. Grain and error diffusion belong to the final pixel grid."""
    if len(palette) != 768:
        raise ValueError('Expected a 256-colour book')
    colours = [palette[i:i+3] for i in range(0, len(palette), 3)]
    width, height = size
    # Z-buffered edges of the sitter can retain a little coverage alpha.
    plate = Image.new('RGB', master.size, '#c6bba8')
    plate.paste(master, mask=master.getchannel('A'))
    image = plate.resize(size, Image.Resampling.LANCZOS)
    image = image.filter(ImageFilter.UnsharpMask(radius=.76, percent=55, threshold=4))
    result = Image.frombytes('P', size, plain) if plain is not None else Image.new('P', size)
    result.putpalette(palette)
    grain = Random(1931)
    # Diffuse just under half the error, reversing direction on alternate lines.
    # Keep the same grain on all three channels so the paper stays neutral.
    errors = [[0.] * 3 for _ in range(width+2)]
    for y in range(height):
        below = [[0.] * 3 for _ in range(width+2)]
        step = -1 if y % 2 else 1
        for x in range(width)[::step]:
            if mask is not None and not mask.getpixel((x, y)):
                continue
            noise = grain.uniform(-6, 6)
            rgb = [v + e + noise for v, e in zip(image.getpixel((x, y)), errors[x+1])]
            r, g, b = rgb

            def distance(index):
                cr, cg, cb = colours[index]
                return 3*(r-cr)**2 + 4*(g-cg)**2 + 2*(b-cb)**2

            # Zero is the sprite key, not an ink, even in deep shadow.
            index = min(range(1, 256), key=distance)
            result.putpixel((x, y), index)
            for channel, (v, ink) in enumerate(zip(rgb, colours[index])):
                error = (v - ink) / 36
                errors[x+1+step][channel] += 7 * error
                below[x+1-step][channel] += 3 * error
                below[x+1][channel] += 5 * error
                below[x+1+step][channel] += error
        errors = below
    return result


def main(out, pack):
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'ui_art'))
    import layout

    with Image.open(out / 'accountant.png') as master:
        if master.mode != 'RGBA' or master.getchannel('A').getextrema()[0] == 0:
            raise ValueError('Expected full Grease Pencil coverage behind the portrait')
        for res in layout.SETS:
            book = pack / 'Graphics' / 'Interface' / res / 'Newspaper.bmp'
            with Image.open(book) as bmp:
                if bmp.mode != 'P':
                    raise ValueError(f'Expected an indexed book: {book}')
                palette = bmp.getpalette()
            size = layout.SPRITES[res][0, 2][:2]
            print_tab(master, size, palette).save(out / f'accountant-{res}.png')


if __name__ == '__main__':
    main(Path(sys.argv[1]), Path(sys.argv[2]))
