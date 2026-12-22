# SPDX-License-Identifier: GPL-3.0-or-later
"""Print the alternative tab sitting (tab_models.py) with the finished book palette.

Only the openings and the Help button change: rims, neighbours, offsets and the
palette itself are those of the normal pack. The masters are built on the printed
grid, so the 800 openings are a plain box reduction with no resampling halo.
"""
from pathlib import Path

from PIL import Image, ImageChops, ImageEnhance, ImageFilter

from . import layout, trio
from .tab_frames import CUTS, MASTERS, SUBJECTS, UNIT

# A tab at rest sits a little back from the light; the chosen one is lit in full.
REST, CHOSEN = .93, 1.05
CAST = '#1a0d0b'
# Ribbon red, green, blue and orange (convert.py), with the reach of each.
SIGNAL = {2: 30000, 5: 12000, 6: 2500, 7: 6500}


def load(folder):
    """All masters, or a clear error. A part sitting never reaches a pack."""
    shots = {}
    for name, size in MASTERS.items():
        path = Path(folder)/f'{name}.png'
        if not path.is_file():
            raise ValueError(f'missing tab render: {path} (run tools/ui_art/tab_models.py in Blender)')
        with Image.open(path) as im:
            if im.size != tuple(v*UNIT for v in size) or im.mode != 'RGBA':
                raise ValueError(f'invalid tab render: {path}')
            low, high = im.getchannel('A').getextrema()
            if high != 255 or (low == 255) != name.startswith('tab-'):
                raise ValueError(f'invalid tab coverage: {path}')
            shots[name] = im.copy()
    return shots


def proof(master, size, lit):
    """The middle of the frame, reduced to the opening."""
    w, h = (v*UNIT for v in size)
    x, y = (master.width-w)//2//UNIT*UNIT, (master.height-h)//2//UNIT*UNIT
    page = master.convert('RGB').crop((x, y, x+w, y+h)).resize(size, Image.Resampling.BOX)
    page = page.filter(ImageFilter.UnsharpMask(radius=.7, percent=60, threshold=2))
    page = ImageEnhance.Color(page).enhance(1.12)
    return ImageEnhance.Brightness(page).enhance(CHOSEN if lit else REST)


def button(master):
    """Help stands free on the cover: its mark and a short shadow, the rest see-through."""
    cover = master.getchannel('A')
    shade = Image.new('L', master.size)
    shade.paste(cover, (round(1.2*UNIT), round(1.4*UNIT)))
    under = Image.new('RGBA', master.size, CAST)
    under.putalpha(ImageChops.lighter(shade, cover))
    size = master.width//UNIT, master.height//UNIT
    flat = Image.alpha_composite(under, master).convert('RGBa').resize(size, Image.Resampling.BOX).convert('RGBA')
    mask = flat.getchannel('A').point(lambda a: 255 if a >= 112 else 0)
    page = Image.new('RGB', size, CAST)
    page.paste(flat, mask=flat.getchannel('A'))
    return page.filter(ImageFilter.UnsharpMask(radius=.7, percent=50, threshold=2)), mask


def etch(page, colours):
    """Nearest ink with a light diffusion. The four signal inks of the hat ribbons serve
    their own hues only: next to a flesh tone or a navy they would sparkle.
    """
    w, h = page.size
    source = page.tobytes()
    out = bytearray(w*h)
    carry = [[0.]*3 for _ in range(w+2)]
    memo = {}

    def far(rgb, i):
        return sum(k*(a-b)**2 for k, a, b in zip((3, 4, 2), rgb, colours[i]))

    for y in range(h):
        below = [[0.]*3 for _ in range(w+2)]
        step = -1 if y % 2 else 1
        for x in range(w)[::step]:
            true = tuple(source[3*(y*w+x):3*(y*w+x)+3])
            wish = tuple(round(v+c) for v, c in zip(true, carry[x+1]))
            if (true, wish) not in memo:
                # Slot zero is the sprite's transparency, not an ink.
                memo[true, wish] = min((i for i in range(1, 256) if i not in SIGNAL or far(true, i) < SIGNAL[i]),
                                       key=lambda i: far(wish, i))
            index = out[y*w+x] = memo[true, wish]
            for c in range(3):
                error = max(-24, min(24, wish[c]-colours[index][c]))/60
                carry[x+1+step][c] += 7*error
                below[x+1-step][c] += 3*error
                below[x+1][c] += 5*error
        carry = below
    return bytes(out)


def stamp(shots, res, file, frame, pixels, colours):
    """Replace the picture of one strip, selected tab or Help state. Other frames pass through."""
    cut = CUTS[res]
    if file == 2 and frame in (121, 122):
        page, mask = button(shots[f"help-{'down' if frame == 122 else 'up'}-{cut}"])
        printed = Image.frombytes('L', page.size, etch(page, colours))
        return Image.composite(printed, Image.new('L', page.size), mask).tobytes()
    if file not in (0, 2) or not 0 <= frame <= 4:
        return pixels
    out = Image.frombytes('L', layout.SPRITES[res][file, frame][:2], pixels)
    for tab in range(1, 5) if frame == 0 else (frame,):
        box = trio.tab_box(res, frame, tab=tab, file=file)
        size = box[2]-box[0], box[3]-box[1]
        page = proof(shots[f'tab-{SUBJECTS[2*file+tab-1]}-{cut}'], size, frame == tab)
        printed = Image.frombytes('L', size, etch(page, colours))
        out.paste(printed, box, out.crop(box).point([0]+[255]*255))
    return out.tobytes()
