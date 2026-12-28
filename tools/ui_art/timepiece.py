# SPDX-License-Identifier: GPL-3.0-or-later
"""The city clock: a pewter travelling clock with a square bezel, a gilt chapter ring and a speed gauge in its dome."""
import math

from PIL import Image, ImageDraw
import numpy as np

import kit

W, H = 67, 88
CENTRE = (33.5, 43.5)
# Pewter from the lit arris to the recess, then the silvered dial and the gilt ring.
PEWTER = ('#b8a98e', '#7c705a', '#413b30')
STEEL = ('#645d4e', '#3f392d', '#1c1a15')
SILVER = ('#fffdf4', '#dcd2be', '#b4a894')
GILT = ('#ffe08a', '#d8a640', '#a0702c')
DOME = ('#b49a68', '#8a7448', '#54462c')
INK, WHITE = '#2a2519', '#fffdf2'
DAYS = {'M': '10001 11011 10101 10101 10001 10001 10001', 'O': '01110 10001 10001 10001 10001 10001 01110',
        'N': '10001 11001 11001 10101 10011 10011 10001', 'T': '11111 10101 00100 00100 00100 00100 01110',
        'U': '10001 10001 10001 10001 10001 10001 01110', 'E': '11111 10001 10100 11100 10100 10001 11111',
        'W': '10001 10001 10001 10101 10101 11011 10001', 'D': '11110 10001 10001 10001 10001 10001 11110',
        'H': '10001 10001 10001 11111 10001 10001 10001', 'F': '11111 10001 10100 11100 10100 10000 11100',
        'R': '11110 10001 10001 11110 10100 10010 10011', 'I': '01110 00100 00100 00100 00100 00100 01110'}


def rgb(colour):
    return tuple(int(colour[i:i+2], 16) for i in (1, 3, 5))


def layer():
    return Image.new('RGBA', (W, H))


def metal(tones, seed):
    return kit.brushed(W, H, seed, *map(rgb, tones))


def polar(turn, r, centre=CENTRE):
    a = math.tau*turn
    return centre[0] + r*math.sin(a), centre[1] - r*math.cos(a)


def outline(k):
    """The case with its waisted shoulders and cut feet, drawn in by `k` pixels."""
    return [(4+k, 9+k), (10+k, 2+k), (57-k, 2+k), (63-k, 9+k), (64-k, 24), (64-k, 72), (54-k*.6, 87-k), (13+k*.6, 87-k), (3+k, 72), (3+k, 24)]


def case(fast):
    picture = kit.Pic(W, H)
    # Lugs for the carrying strap, two on each side.
    for y in (22, 56):
        for x in (0, 57):
            lug = picture.rect(x, y, x+10, y+9, 1.5)
            picture.paint(lug, metal(PEWTER, 5))
            picture.bevel(lug, 2, .7)
    shell = picture.poly(outline(0))
    picture.paint(shell, metal(STEEL, 22))
    picture.bevel(shell, 3, .7)
    for k in (2.4, 4.6, 6.8):    # reeded flanks
        groove = picture.poly(outline(k)) - picture.poly(outline(k+.9))
        picture.tone(np.clip(groove, 0, 1), -.45)
    # The bezel is a raised square block over the reeding.
    block = picture.rect(8, 18, 59, 71, 4)
    picture.shadow(block, 1, 1.5, 2, .5)
    picture.paint(block, metal(PEWTER, 9))
    picture.bevel(block, 3, .7)
    rim = picture.rect(12, 22, 55, 65)
    picture.paint(rim, kit.flat(W, H, rgb(SILVER[0])))
    well = picture.rect(13, 23, 54, 64)
    picture.paint(well, metal((PEWTER[0], '#a2957d', '#847862'), 11))
    picture.bevel(1-well, 2, .55, inside=well)
    for k in (6, 9):            # engraved corners
        for sx in (-1, 1):
            for sy in (-1, 1):
                x, y = 33.5+sx*20.5, 43.5+sy*20.5
                picture.tone(picture.line([(x-sx*k, y), (x, y-sy*k)], .8), -.3)
    ring = picture.poly([polar((i+.5)/8, 20.6) for i in range(8)])
    picture.shadow(ring, .7, 1, 1.4, .5)
    picture.paint(ring, metal(GILT, 31))
    picture.bevel(ring, 1.6, .7)
    for i in range(24):         # etched: a long stroke on the hour, a short one between
        picture.tone(picture.line([polar(i/24, 13.6 if i % 2 else 13.2), polar(i/24, 15.4 if i % 2 else 18.2)], .8), -.38 if i % 2 else -.6)
    dial = picture.circle(*CENTRE, 13.4)
    picture.paint(dial, metal(SILVER, 17))
    if not fast:                # the sky, softly, in the upper left of the enamel
        for r, tone in ((11.5, .10), (8.5, .14), (5.5, .18)):
            picture.tone(picture.circle(29.5, 37.5, r)*dial, tone)
    picture.bevel(1-dial, 1.4, .5, inside=dial)
    if fast:
        # At full speed the hands are a blur: three turned sectors on the bare dial.
        for turn, tone in ((0, .16), (1/3, -.12), (2/3, -.5)):
            sector = picture.poly([CENTRE] + [polar(turn + i/36, 13.2) for i in range(13)])
            picture.tone(sector * dial, tone)
        for turn in (0, 1/3, 2/3):
            picture.tone(picture.line([CENTRE, polar(turn, 13)], .8), -.4)
    plate = picture.rect(15, 73, 52, 85, 2)
    picture.shadow(plate, 0, 1, 1.4, .6)
    picture.paint(plate, metal((PEWTER[1], '#5e543f', PEWTER[2]), 3))
    picture.bevel(plate, 1.6, .6)
    card = picture.rect(18, 75, 49, 83.5)
    picture.paint(card, metal((SILVER[1], '#c6bba3', PEWTER[0]), 8))
    picture.bevel(1-card, 2.2, .75, inside=card)
    for x in (18.6, 48.4):      # the card turns away at both ends
        picture.tone(picture.rect(x-1.6, 75, x+1.6, 83.5)*card, -.3)
    dome = picture.ellipse(14, 1, 53, 23) * picture.rect(14, 0, 53, 19)
    picture.shadow(dome, 0, 1.2, 1.6, .5)
    picture.paint(dome, metal(DOME, 41))
    picture.bevel(dome, 2.4, .7)
    gauge = picture.ellipse(18, 3.5, 49, 23) * picture.rect(18, 3, 49, 16.5)
    picture.paint(gauge, metal(('#dcc490', '#b09664', '#846c42'), 43))
    picture.bevel(1-gauge, 1.4, .5, inside=gauge)
    for i in range(5):
        a = (i-2)/8.6
        picture.paint(picture.line([polar(a, 9.4, (33.5, 15.5)), polar(a, 11.4, (33.5, 15.5))], .9), kit.flat(W, H, rgb(INK)))
    return picture.image(threshold=.5)


def baton(turn, tail, reach, wide, inks, centre=CENTRE):
    """A tapered hand: `inks` for the body, the lit edge and the tip."""
    big = Image.new('RGBA', (W*8, H*8))
    d = ImageDraw.Draw(big)
    dark, lit, tip = inks

    def at(r, side):
        x, y = polar(turn, r, centre)
        return (x + side*math.cos(math.tau*turn))*8, (y + side*math.sin(math.tau*turn))*8
    d.polygon([at(-tail, -wide*.7), at(-tail, wide*.7), at(reach-3, wide), at(reach, 0), at(reach-3, -wide)], dark)
    d.polygon([at(reach-6, -wide*.9), at(reach-6, wide*.9), at(reach-3, wide), at(reach, 0), at(reach-3, -wide)], tip)
    d.line([at(-tail+.6, -wide*.35), at(reach-6, -wide*.45)], lit, 4)
    image = big.resize((W, H), Image.Resampling.BOX)
    image.putalpha(image.getchannel('A').point(lambda a: 255 if a >= 105 else 0))
    return image


def hand(i):
    im = baton(i/25, 2.5, 15.5, 1.3, (INK, '#5a5034', INK))
    d = ImageDraw.Draw(im)
    d.rectangle((33, 42, 34, 45), INK)
    d.rectangle((32, 43, 35, 44), INK)
    d.point((33, 43), GILT[1])
    return im


def clock():
    normal = case(False)
    frames = [normal] + [hand(i) for i in range(25)]
    for day in ('MON', 'TUE', 'WED', 'THU', 'FRI'):
        plate = layer()
        for i, ch in enumerate(day):
            for y, row in enumerate(DAYS[ch].split()):
                for x, bit in enumerate(row):
                    if bit == '1':
                        # Each cut letter catches the light along its lower lip.
                        for dx, dy, ink in ((1, 1, WHITE), (0, 0, INK)):
                            if dy == 0 or plate.getpixel((24+7*i+x+dx, 76+y+dy))[3] == 0:
                                plate.putpixel((24+7*i+x+dx, 76+y+dy), (*rgb(ink), 255))
        frames.append(plate)
    lit = Image.new('RGBA', (W*8, H*8))
    for i in range(12):
        d = ImageDraw.Draw(lit)
        for wide, a, b, ink in ((18, 14, 19.4, GILT[0]), (9, 14.4, 19, WHITE)):
            d.line([tuple(v*8 for v in polar(i/12, a)), tuple(v*8 for v in polar(i/12, b))], ink, wide)
        im = lit.resize((W, H), Image.Resampling.BOX)
        im.putalpha(im.getchannel('A').point(lambda a: 255 if a >= 120 else 0))
        frames.append(im)
    for i in range(5):
        # The gauge needle swings from the left stop to the right.
        frames.append(baton((i-2)/8.6, 0, 9.5, 1, (INK, INK, '#7a1512'), (33.5, 15.5)))
    return frames + [normal, case(True)]


def switches(face):
    frames = []
    for direction, width in [(-1, 19), (1, 20)]:
        for state in range(3):
            # A fin of the case with an arrow cut through to the light.
            pic = kit.Pic(width, 16)
            flip = (lambda x, w=width: x) if direction < 0 else (lambda x, w=width: w-x)
            fin = pic.poly([(flip(x), y) for x, y in ((1, 5), (7, 0), (18, 0), (18, 4), (14, 12), (6, 15.6), (1, 15.6))])
            pic.paint(fin, kit.brushed(width, 16, 7+state, *map(rgb, STEEL)))
            pic.bevel(fin, 2, .75)
            arrow = pic.poly([(flip(x), y) for x, y in ((3, 7.6), (9.4, 2.4), (9.4, 5.2), (15.4, 4.4), (12.6, 9.6), (9.4, 9.8), (9.4, 12.6))])
            pic.paint(arrow, kit.flat(width, 16, rgb((GILT[1], WHITE, '#6d6654')[state])))
            if state != 2:
                pic.bevel(arrow, 1.2, .4)
            frames.append(pic.image(threshold=.5))
    # Network request indicators (unused in single player), then the panel drag mask.
    for colour in (GILT[1], WHITE, '#6d6654'):
        badge = layer()
        d = ImageDraw.Draw(badge)
        d.arc((26, 7, 40, 21), 200, 330, colour, 2)
        d.polygon([(37, 9), (43, 12), (38, 16)], colour)
        frames.append(badge)
    mask = Image.new('RGBA', face.size, 'white')
    mask.putalpha(face.getchannel('A'))
    frames.append(mask)
    return frames
