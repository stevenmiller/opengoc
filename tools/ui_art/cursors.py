# SPDX-License-Identifier: GPL-3.0-or-later
"""Draw the optional cursor and map kit. Run after tools/blender/loading/render.py, with the same OUT."""
import argparse
import math
from pathlib import Path
import sys

from PIL import Image, ImageDraw

# Share specifications with the packer when invoked beside render.py.
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from ui_art.cursor_convert import DOTS, POINTERS, WIDTHS
from loading import scenes

IVORY, SKY, GOLD = '#fff7d7', '#47cdff', '#c3964b'
BRONZE, INK, HONEY = '#86552b', '#1c1d23', '#ffd68e'
BLUE = '#3255eb'
RED = '#d82a2d'  # the Fan palette remaps the red face for slots 4–7
WHITE = '#ffffff'


def dot(i, size):
    """A one-pixel lip, specular pinprick and coloured glass centre."""
    im = Image.new('RGBA', size)
    d = ImageDraw.Draw(im)
    if i >= 7:
        n = i - 7
        colour = [BRONZE, '#ad6a45', GOLD, HONEY][n % 4]
        d.rounded_rectangle((0, 0, 3, 3), 1, '#503532')
        d.rectangle((1, 1, 2, 2), colour)
        d.point((1 + n // 4 % 2, 1 + n // 8), IVORY)
    elif i == 6:
        d.rounded_rectangle((0, 0, 5, 5), 2, outline=WHITE)
    else:
        colour = [RED, '#25ae48', BLUE, '#f2971d', SKY, WHITE][i]
        d.rounded_rectangle((0, 0, 5, 5), 2, INK)
        d.rounded_rectangle((1, 1, 4, 4), 1, colour)
        d.point((2, 1), IVORY)
        if i == 4:
            d.line((2, 4, 3, 4), BLUE)
    return im


def watch(im, phase):
    """Twelve poses of a brass fob with a ruby bearing and a seconds dial."""
    d = ImageDraw.Draw(im)
    d.ellipse((14, 0, 24, 10), outline=INK, width=3)
    d.ellipse((15, 1, 23, 9), outline=GOLD)
    d.rectangle((16, 5, 22, 9), BRONZE, INK)
    for x in (17, 19, 21):
        d.line((x, 6, x, 8), HONEY)
    for r, colour in enumerate((INK, BRONZE, GOLD, HONEY, INK, '#aaa292', IVORY)):
        box = (r, 8+r, 38-r, 46-r)
        d.ellipse(box, colour)
        if r in (1, 2):
            d.arc(box, 180, 305, WHITE if r == 2 else GOLD)
        if r == 3:
            d.arc(box, 20, 140, BRONZE)

    def point(step, length):
        a = step * math.pi / 6
        return round(19 + length*math.sin(a)), round(27 - length*math.cos(a))

    for i in range(12):
        d.line([point(i, 11 if i%3 == 0 else 12), point(i, 13)], INK if i%3 == 0 else BRONZE)
    d.ellipse((16, 31, 22, 37), outline=GOLD)
    d.line((19, 34, 21, 33), RED)
    d.line([point(8+phase/12, 8), (19, 27)], INK, width=2)
    d.line([point(phase, -3), point(phase, 10)], INK)
    d.ellipse((17, 25, 21, 29), RED, INK)
    d.point((18, 26), WHITE)


def arrow(d, x=0, y=0):
    points = [(0, 0), (0, 15), (4, 12), (8, 19), (12, 17), (8, 10), (13, 10)]
    d.polygon([(x+a, y+b) for a, b in points], IVORY, INK)
    d.polygon([(x+2, y+4), (x+10, y+9), (x+6, y+9), (x+10, y+17)], GOLD)
    d.line((x+1, y+2, x+1, y+12), WHITE)


def order(d, i):
    d.ellipse((4, 4, 25, 25), INK)
    d.ellipse((5, 5, 24, 24), IVORY, GOLD)
    if i == 21:
        d.rounded_rectangle((10, 12, 17, 18), 3, outline=INK)
        d.polygon([(6, 10), (18, 10), (20, 8), (20, 13), (23, 20),
                   (18, 22), (15, 15), (9, 15), (9, 14), (6, 14)], INK)
        d.line((7, 11, 16, 11), '#bcbcbc')
        d.line((17, 15, 20, 20), BRONZE, width=2)
        d.rectangle((12, 11, 15, 13), '#666666', INK)
    elif i == 22:
        d.polygon([(6, 20), (15, 9), (18, 7), (20, 7), (22, 9), (22, 11),
                   (20, 13), (9, 21), (10, 22), (9, 23), (5, 20)], BRONZE, INK)
        d.line((10, 18, 19, 9), GOLD, width=2)
        d.line((14, 13, 18, 9), HONEY)
        d.line((6, 19, 9, 22), INK)
    elif i == 23:
        for x, y in [(9, 13), (16, 7)]:
            d.ellipse((x, y, x+4, y+5), INK)
            d.line((x+1, y+5, x+3, y+5), INK)
            d.rectangle((x+1, y+7, x+3, y+8), BRONZE)
    else:
        d.polygon([(8, 8), (18, 8), (15, 11), (22, 18), (18, 22), (11, 15), (8, 18)], RED, INK)
        d.line((10, 10, 19, 19), HONEY)
    d.polygon([(0, 0), (10, 0), (7, 3), (9, 5), (5, 9), (3, 7), (0, 10)], IVORY, INK)
    d.line((2, 2, 6, 6), GOLD)


def pointer(i, size):
    im = Image.new('RGBA', size)
    d = ImageDraw.Draw(im)
    if i >= 25:
        watch(im, i-25)
    elif i >= 21:
        order(d, i)
    elif i == 20:
        arrow(d)
        for colour, radius in [(INK, 2), (GOLD, 1)]:
            for x, y in [(12, 6), (12, 5), (12, 4), (13, 3), (14, 2), (15, 2), (16, 2),
                         (17, 2), (18, 3), (19, 4), (19, 5), (19, 6), (19, 7), (18, 8),
                         (17, 9), (16, 10), (15, 11), (15, 12), (15, 13)]:
                d.ellipse((x-radius, y-radius, x+radius, y+radius), colour)
        d.ellipse((13, 15, 17, 19), GOLD, INK)
        d.line((13, 4, 15, 2), IVORY)
    elif i == 19:
        d.arc((1, 0, 19, 18), 180, 360, INK, 5)
        d.arc((2, 1, 18, 17), 180, 360, IVORY, 3)
        for x in (3, 17):
            d.polygon([(x-3, 9), (x+3, 9), (x, 16)], GOLD, INK)
    elif i in (14, 15):
        d.line((3, 3, 11, 11), INK, width=5)
        d.line((3, 3, 11, 11), IVORY)
        d.polygon([(0, 0), (7, 0), (0, 7)], GOLD, INK)
        d.polygon([(14, 14), (7, 14), (14, 7)], IVORY, INK)
        if i == 15:
            im = im.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    elif 11 <= i <= 13:
        axis = Image.new('RGBA', (21, 9))
        a = ImageDraw.Draw(axis)
        a.polygon([(0, 4), (5, 0), (5, 3), (15, 3), (15, 0), (20, 4), (15, 8),
                   (15, 5), (5, 5), (5, 8)], IVORY, INK)
        a.line((2, 4, 5, 4), GOLD)
        vertical = axis.transpose(Image.Transpose.ROTATE_270)
        if i == 11:
            im.alpha_composite(axis, (0, 6))
            im.alpha_composite(vertical, (6, 0))
            d.rectangle((8, 8, 12, 12), GOLD, INK)
            d.point((10, 10), WHITE)
        else:
            im = axis if i == 12 else vertical
    elif i == 10:
        for x, y in [(1, 0), (0, 1), (-1, 0), (0, -1)]:
            d.line((8+x*3, 8+y*3, 8+x*8, 8+y*8), INK, width=3)
            d.line((8+x*3, 8+y*3, 8+x*7, 8+y*7), IVORY)
        d.ellipse((4, 4, 12, 12), outline=INK, width=3)
        d.ellipse((5, 5, 11, 11), outline=GOLD)
        d.point((8, 8), WHITE)
    elif i == 9:
        d.ellipse((0, 0, 20, 20), IVORY, INK, width=4)
        arrow(d, 3)
        d.ellipse((1, 1, 19, 19), outline=RED, width=2)
        d.line((4, 16, 16, 4), INK, 5)
        d.line((4, 16, 16, 4), RED, 2)
    else:
        arrow(d)
    return im


def render(folder):
    folder.mkdir(parents=True, exist_ok=True)
    for i, spec in POINTERS.items():
        pointer(i, spec[:2]).save(folder / f'pointer-{i}.png')
    for i, size in enumerate(DOTS):
        dot(i, size).save(folder / f'dot-{i}.png')
    for name, picture in scenes(folder):
        for width in WIDTHS:
            picture.resize((width, width * 3 // 4), Image.Resampling.LANCZOS).save(folder / f'{name}{width}.png')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out', type=Path)
    render(parser.parse_args().out)
