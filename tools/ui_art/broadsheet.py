# SPDX-License-Identifier: GPL-3.0-or-later
"""Ink on folded news stock. All text boxes used by play stay clear for live type."""
from functools import lru_cache
from random import Random

import numpy as np
from PIL import Image, ImageDraw, ImageOps

import enamel
import illustrations
import kit
import press_type

INK = (37, 34, 31)
RULE = (87, 81, 74)
STOCK = (224, 221, 210)


def stock(w, h, seed):
    paper = kit.paper(w, h, seed, STOCK, (167, 159, 142))
    tooth = kit.value_noise(w, h, 1, 1, seed + 19)
    return Image.fromarray(np.clip(255*paper + 11*(tooth[..., None] - .5), 0, 255).astype('uint8')).convert('RGBA')


@lru_cache(maxsize=32)
def cap(ch):
    return press_type.letter(ch, 'HEADLINE', None)


def imprint(im, text, box):
    """The small caps on the edition slug and the ears of the paper."""
    x, y, w, h = box
    height = press_type.FACES['HEADLINE'][1]
    letters = [cap(ch) if ch != ' ' else Image.new('L', (9, height)) for ch in text]
    word = Image.new('L', (sum(g.width + 3 for g in letters), height))
    pen = 0
    for g in letters:
        word.paste(g, (pen, 0))
        pen += g.width + 3
    im.paste(INK, (x, y, x+w, y+h), word.resize((w, h), Image.Resampling.LANCZOS))


def column(im, x, top, width, seed):
    """Justified miniature columns: stems, bowls, indent, ragged last line and a heavier crosshead."""
    rng = Random(seed)
    scale = 3
    step = 17 if im.height > 280 else 15
    w = width * scale
    mask = Image.new('L', (w, (im.height-top)*scale))
    d = ImageDraw.Draw(mask)
    y = 0
    while y < mask.height:
        lines = rng.randint(4, 10)
        for row in range(lines):
            head = row == 0
            tall = step if head else rng.randrange(step//2, step-3)
            x0 = rng.randrange(3, w//6) if head else (12 if row == 1 else 1)
            end = w-x0 if head else rng.randrange(w//2, w-3) if row == lines-1 else w
            while x0 < end-4:
                word = min(end-x0, rng.randint(12, 46) if head else rng.randint(6, 33))
                ink = rng.randrange(152, 201) if head else rng.randrange(86, 153)
                base = y + step
                # Short broken runs with counters and occasional high stems.
                d.rectangle((x0, base-tall+3, x0+word-1, base-2), ink)
                pos = x0
                while pos < x0+word:
                    d.line((pos, base-tall, pos, base), min(255, ink+36), 2)
                    gap = rng.randint(3, 6)
                    if pos+gap < x0+word:
                        d.line((pos+gap-1, base-tall+2, pos+gap-1, base), 12)
                    pos += gap
                x0 += word + rng.randint(4, 9)
            y += step + (5 if head else rng.randint(-1, 1))
            if y >= mask.height:
                break
        y += rng.randrange(7, 17)
    mask = mask.resize((width, im.height-top), Image.Resampling.LANCZOS)
    im.paste(INK, (x, top, x+width, im.height), mask)


def photo(im, box, seed, portraits):
    """A screened publicity still from the kit or a suit, tie, face and hat from the studio strips."""
    x, y, w, h = box
    # All sections share these frames. Use decorative city views, never
    # a fixed pair of faces that might be mistaken for story subjects.
    picture = {7: 'insert-frontage', 8: 'book-city', 9: 'book-vault'}[seed]
    if picture in enamel.ART:
        still = ImageOps.fit(enamel.ART[picture], (w, h), Image.Resampling.LANCZOS)
    elif portraits is None:
        still = illustrations.snapshot(w, h, seed, 'trio')
    else:
        still = Image.new('RGB', (w, h), (173, 171, 164))
        for i, name in enumerate(('suit', 'tie', f'face-{seed%30}', 'hat')):
            with Image.open(portraits / (name + '.png')) as strip:
                n = strip.height
                left = ((seed+i) % (strip.width//n))*n
                part = strip.crop((left, 0, left+n, n)).resize((h, h), Image.Resampling.LANCZOS)
            still.paste(part, ((w-h)//2, 0), part)
    tone = np.asarray(still.convert('L'), dtype=np.float32)
    yy, xx = np.indices((h, w))
    screened = np.clip(tone + 26*(2*((xx+yy) % 2)-1), 0, 255).astype('uint8')
    im.paste(ImageOps.colorize(Image.fromarray(screened), INK, STOCK), (x, y))
    ImageDraw.Draw(im).rectangle((x-2, y-2, x+w+1, y+h+1), outline=INK)


def book_columns(im, scale):
    # The press block follows the live sub-head. The outside columns stay
    # on the book and start below even the 80px live portrait.
    # Leave two deck lines clear even when the compact page uses full-size type.
    top = round(285*scale) if scale == 1 else 253
    for index, (start, end) in enumerate(((58, 125), (642, 721))):
        x, width = round(start*scale), round((end-start)*scale)
        rail = stock(width, round(575*scale)-top, 15+index)
        ImageDraw.Draw(rail).line((0, 0, width, 0), RULE)
        column(rail, 1, 4, width-2, 51+index)
        # This is also exposed on ordinary pages. Let the ink show through
        # the paper faintly; keep full ink only on the actual news blocks.
        paper = im.crop((x, top, x+width, top+rail.height))
        im.paste(Image.blend(paper, rail.convert(im.mode), .15), (x, top))


def piece(w, h, index, portraits=None):
    im = stock(w, h, 19000+index)
    d = ImageDraw.Draw(im)
    if index < 4:
        d.rectangle((0, 0, w-1, h-1), outline=RULE)
        imprint(im, ('LATE', 'CITY', 'AM', 'FINAL')[index], (3, 2, w-6, h-4))
    elif index in (4, 5):
        for y in (0, 2, h-2, h-1):
            d.line((0, y, w, y), RULE)
        for x, label in ((2, 'METRO'), (w//2-35, 'INDEPENDENT'), (w-45, 'EXTRA')):
            imprint(im, label, (x, 4, len(label)*6, h-7))
        for x in (w//5, 4*w//5):
            d.polygon([(x-4,h//2), (x,h//2-3), (x+4,h//2), (x,h//2+3)], RULE)
    elif index in (6, 10):
        d.line((0, 0, w, 0), INK)
        d.line((0, h-1, w, h-1), RULE)
    elif index == 7:
        d.line((0, 0, w, 0), INK)
        for c in range(5):
            x, end = c*w//5, (c+1)*w//5
            d.line((x, 3, x, h), RULE)
            column(im, x+4, 5, end-x-7, 32+c)
        d.line((w-1, 3, w-1, h), RULE)
        # A small feature below the fold, distinct from the game's own
        # event portrait which can appear to the left of the headline.
        x, y, width = 3*w//5 + 5, h//6, w//5 - 10
        height = width
        im.paste(STOCK, (x-3, y-5, x+width+3, y+height+17))
        photo(im, (x, y, width, height), 7, portraits)
        imprint(im, 'CITY DESK', (x+7, y+height+5, width-14, 8))
    elif index in (8, 9):
        photo(im, (5, 4, w-10, h-9), index, portraits)
    elif index in (12, 13):
        # Curved outer edges over the binding. Mirrored at the fore-edge.
        x = np.arange(w, dtype=np.float32) / w
        light = 1 - .38*np.exp(-x*7) + .04*np.exp(-((x-.55)*5)**2)
        im = Image.fromarray((np.asarray(im.convert('RGB'))*light[None, :, None]).astype('uint8')).convert('RGBA')
        if index == 13:
            im = ImageOps.mirror(im)
    elif index in (14, 15):
        # A wrapped deck: never cover the photo or the ends of live type.
        im = Image.new('RGBA', (w, h))
        x = 1 if index == 14 else w-2
        ImageDraw.Draw(im).line((x, 3, x, h//3), RULE)
    return im
