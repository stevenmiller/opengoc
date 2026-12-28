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
from blender.portraits import convert

INK = (37, 34, 31)
RULE = (87, 81, 74)
HAIR = (158, 154, 145)      # between columns
STOCK = (218, 217, 209)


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


def glyph(d, rng, x, base, tall, ink, heavy):
    """One sham letter of lower case: a bowl, an arch, a stem or a hook. Returns its advance."""
    bold, high = 1+heavy, tall+tall*5//9
    kind = rng.choice('oooeeeaanniittslldbhpru')
    w = 2 if kind in 'il' else 3 if kind in 'tr' else rng.choice((5, 5, 6))
    top = base-tall
    if kind in 'oedbp':
        d.ellipse((x, top, x+w, base), outline=ink, width=1+bold)
    if kind in 'eas':
        d.line((x+1, base-tall//2, x+w-1, base-tall//2), ink, 1)
    if kind == 's':
        d.arc((x, top, x+w, base-tall//2+1), 90, 360, ink, 1+bold)
        d.arc((x, base-tall//2-1, x+w, base), 270, 180, ink, 1+bold)
    if kind == 'a':
        d.arc((x, top, x+w, base), 180, 360, ink, 1+bold)
        d.line((x+w, top+2, x+w, base), ink, 1+bold)
        d.arc((x, base-tall//2, x+w, base), 0, 360, ink, 1)
    if kind in 'nhr':
        d.arc((x, top, x+w, base), 180, 360, ink, 1+bold)
    if kind in 'nhu':
        d.line((x+w, top+2, x+w, base), ink, 1+bold)
    if kind == 'u':
        d.arc((x, top, x+w, base), 0, 180, ink, 1+bold)
    if kind in 'nriutbhlpd':
        stem = x+w if kind == 'd' else x+1
        d.line((stem, base-high if kind in 'tbhld' else top, stem, base+(tall//3 if kind == 'p' else 0)), ink, 1+bold)
    if kind == 't':
        d.line((x-1, top, x+w, top), ink, 1)
    return w+2


def column(im, x, top, width, seed):
    """Justified miniature columns: sham words, an indent, a ragged last line and now and then a crosshead."""
    rng = Random(seed)
    scale = 3
    # About the original's six-pixel line pitch and grey, long paragraphs.
    step = 19 if im.height > 280 else 16
    w = width * scale
    mask = Image.new('L', (w, (im.height-top)*scale))
    d = ImageDraw.Draw(mask)
    y = 0
    paragraph = 0
    while y < mask.height:
        head = paragraph % 4 == 0
        for row in range(rng.randint(4, 11)+head):
            title = head and row == 0
            x0 = rng.randrange(w//10, w//5) if title else 13 if row == int(head) else 1
            end = w-x0 if title else w
            # Words first, so that the spaces between them can be stretched to fill the measure.
            words, used = [], 0
            while True:
                n = rng.choice((1, 2, 2, 3, 3, 4, 5, 5, 6, 7, 8, 10))
                if used+n*6+6 > end-x0:
                    break
                words.append(n)
                used += n*6+6
            last = not title and rng.random() < .14
            if last:
                words = words[:max(1, rng.randrange(len(words)+1))]
            base = y+step-4
            ink = rng.randrange(180, 214) if title else rng.randrange(150, 200)
            pen = x0
            spare = 0 if last or title else 1
            for i, n in enumerate(words):
                for _ in range(n):
                    pen += glyph(d, rng, round(pen), base, step*10//19, ink, title)
                    if pen > end-3:
                        break
                left = len(words)-1-i
                rest = sum(words[i+1:])*6.1
                pen += max(3, min(12, (end-pen-rest)/left)) if spare and left else 5
            y += step
            if last or y >= mask.height:
                break
        paragraph += 1
        y += rng.randrange(0, 5)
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
        part = convert.sitter(portraits, seed, seed, convert.attire(seed, seed, hat=True), h)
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
    for index, (start, end) in enumerate(((49, 128), (638, 720))):
        x, width = round(start*scale), round((end-start)*scale)
        rail = stock(width, round(575*scale)-top, 15+index)
        ImageDraw.Draw(rail).line((0, 0, width, 0), RULE)
        column(rail, 1, 4, width-2, 51+index)
        # Slightly lighter through the outer stock, also exposed on Resources.
        paper = im.crop((x, top, x+width, top+rail.height))
        im.paste(Image.blend(paper, rail.convert(im.mode), .9), (x, top))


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
        # Four long inner columns between the two edges on the cover.
        # Keep the feature photos for the story panels, off the index.
        for c in range(4):
            x, end = c*w//4, (c+1)*w//4
            d.line((x, 3, x, h), HAIR)
            column(im, x+4, 5, end-x-7, 32+c)
        d.line((w-1, 3, w-1, h), HAIR)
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
