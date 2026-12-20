# SPDX-License-Identifier: GPL-3.0-or-later
"""A brass register with a sweep hand, twelve progress jewels and a speed window."""
import math

from PIL import Image, ImageDraw

import kit
import sans

INK = '#271d1b'
WINE = '#891e21'
GOLD = '#d7a351'
CREAM = '#fff1c6'


def label(image, cx, top, text, colour):
    """Use the period sans punches, even on machines with no installed fonts."""
    pen = ImageDraw.Draw(image)
    for i, ch in enumerate(text):
        left = cx - 3*len(text) + i*6 + 1
        for y, row in enumerate(sans.cut(ch, False, False)):
            for x in range(5):
                if row & (16 >> x):
                    pen.point((left+x, top+y), colour)


def layer():
    return Image.new('RGBA', (67, 88))


def polar(step, count, r):
    a = math.tau*step/count
    return round(33+r*math.sin(a)), round(46-r*math.cos(a))


def case(fast):
    picture = kit.Pic(67, 88)
    shell = picture.rect(0, 0, 67, 88, 9)
    picture.paint(shell, kit.brushed(67, 88, 22))
    picture.bevel(shell, 3, .76)
    inset = picture.rect(3, 3, 64, 85, 7)
    picture.paint(inset, kit.leather(67, 88, 13))
    picture.bevel(1-inset, 2, .6, inside=inset)
    for radius, light in [(29, True), (26, False)]:
        disk = picture.circle(33.5, 46.5, radius)
        picture.paint(disk, kit.brushed(67, 88, radius) if light else kit.INK)
        picture.bevel(disk, 2, .72)
    face = picture.circle(33.5, 46.5, 20)
    picture.paint(face, kit.stock(67, 88, 31) if not fast else kit.brushed(67, 88, 25))
    picture.bevel(face, 2)
    image = picture.image(threshold=.5)
    d = ImageDraw.Draw(image)
    for i in range(25):
        d.line([polar(i, 25, 19), polar(i, 25, 15 if i%5 == 0 else 17)], INK)
    for i in range(12):
        x, y = polar(i, 12, 23)
        d.ellipse((x-2, y-2, x+2, y+2), '#705440', outline='#b78c50')
    if fast:
        for x in (24, 34):
            d.polygon([(x, 38), (x+10, 46), (x, 54)], WINE)
    d.rounded_rectangle((17, 73, 49, 85), 3, CREAM, INK)
    return image


def hand(i):
    im = layer()
    d = ImageDraw.Draw(im)
    tip = polar(i, 25, 18)
    d.line([polar(i, 25, -6), tip], INK, 3)
    d.line([(33, 46), tip], WINE)
    d.ellipse((30, 43, 36, 49), GOLD, INK)
    d.point((32, 45), CREAM)
    return im


def clock():
    normal = case(False)
    frames = [normal] + [hand(i) for i in range(25)]
    for day in ('MON', 'TUE', 'WED', 'THU', 'FRI'):
        plate = layer()
        label(plate, 33, 75, day, INK)
        frames.append(plate)
    jewels = layer()
    for i in range(12):
        x, y = polar(i, 12, 23)
        d = ImageDraw.Draw(jewels)
        d.ellipse((x-2, y-2, x+2, y+2), '#fff28b', GOLD)
        d.point((x-1, y-1), 'white')
        frames.append(jewels.copy())
    for speed in (1, 2, 4, 8, 10):
        lamp = layer()
        d = ImageDraw.Draw(lamp)
        d.rounded_rectangle((23, 3, 44, 17), 3, INK, GOLD)
        label(lamp, 33, 6, str(speed), CREAM)
        frames.append(lamp)
    return frames + [normal, case(True)]


def switches(face):
    frames = []
    for direction, width in [(-1, 19), (1, 20)]:
        for state in range(3):
            key = Image.new('RGBA', (width, 16))
            d = ImageDraw.Draw(key)
            d.rounded_rectangle((0, 0, width-1, 15), 4, [GOLD, WINE, '#877767'][state], INK)
            d.line((4, 1, width-5, 1), CREAM if not state else INK)
            for x in (6, 12):
                d.line([(x-2*direction, 4), (x+2*direction, 8), (x-2*direction, 12)],
                       [INK, CREAM, '#544941'][state], 2)
            frames.append(key)
    # Network request indicators (unused in single player), then the panel drag mask.
    for colour in (CREAM, GOLD, INK):
        badge = layer()
        label(badge, 33, 6, 'NET', colour)
        frames.append(badge)
    mask = Image.new('RGBA', face.size, 'white')
    mask.putalpha(face.getchannel('A'))
    frames.append(mask)
    return frames
