# SPDX-License-Identifier: GPL-3.0-or-later
"""Tiny, flat-colour organiser prints. Draw directly into each native pixel grid."""
from PIL import Image, ImageDraw

from . import layout, trio


# Dark outlines, cloth and skin, then paper, brass and the accent inks.
INKS = ('211b1b', '44312b', '744533', 'b56d46', 'df9d68', 'ffd5a0',
        'fff4d0', 'ecd59e', 'c4a773', '89724c', '5f421d', 'b37829',
        'eeb448', 'ffe282', '54191b', '922424', 'd54128', '253348',
        '495b6a', '799099', 'bbc4bb', '31483a', '668258', 'a8ad80')
BLACK, BROWN, RUSSET, TAN, SKIN, LIGHT, WHITE, PAPER, BUFF, OCHRE, BRONZE, GOLD, SUN, GLINT, \
    WINE, RED, SCARLET, NAVY, BLUE, SLATE, SILVER, PINE, SAGE, MOSS = range(len(INKS))


class Tile:
    """The drawings use a 76 by 40 grid. Snap vertices, not a finished image."""
    def __init__(self, size):
        self.image = Image.new('L', size, PAPER)
        self.pen = ImageDraw.Draw(self.image)
        self.x, self.y = (size[0]-1)/75, (size[1]-1)/39

    def points(self, xy):
        return [(round(x*self.x), round(y*self.y)) for x, y in zip(xy[::2], xy[1::2])]

    def poly(self, ink, *xy, edge=BLACK):
        self.pen.polygon(self.points(xy), ink, edge)

    def box(self, ink, *xy, edge=None):
        self.pen.rectangle(self.points(xy), ink, edge)

    def oval(self, ink, *xy, edge=BLACK):
        self.pen.ellipse(self.points(xy), ink, edge)

    def line(self, ink, *xy, width=1):
        self.pen.line(self.points(xy), ink, width)


def sitter(p, x, y, coat, fold, hat, band, turn):
    # One-pixel eyes under a shaded brim, nose in profile and wide lapels.
    def shape(colour, *coords, edge=BLACK):
        p.poly(colour, *(x+v*turn if i%2 == 0 else y+v for i, v in enumerate(coords)), edge=edge)
    shape(coat, -16,35, -14,26, -5,21, 4,21, 14,26, 16,35)
    shape(WHITE, -5,20, 4,21, 2,33, -2,33)
    shape(WINE, -2,25, 1,25, 2,27, 0,29, 2,35, -2,35, -1,29, edge=None)
    shape(fold, -10,25, -5,21, -1,34, -10,28, -7,27, edge=None)
    shape(fold, 5,22, 9,25, 7,27, 9,28, 2,34, edge=None)
    shape(SKIN, -7,10, 6,10, 6,15, 8,18, 6,18, 5,23, 0,24, -6,20)
    shape(TAN, -6,13, 5,13, -1,16, -1,21, 3,23, 0,23, -5,20, edge=None)
    shape(BROWN, -7,11, -2,11, -4,18, -6,16, -7,17, edge=None)
    shape(LIGHT, 3,15, 6,17, 3,18, edge=None)
    p.line(BROWN, x, y+14, x+4*turn, y+14)
    p.line(WHITE, x+turn, y+15, x+4*turn, y+15)
    p.line(BLACK, x+3*turn, y+15, x+3*turn, y+16)
    p.line(BROWN, x+turn, y+19, x+2*turn, y+20, x+5*turn, y+20)
    shape(hat, -8,9, -6,1, -3,0, 1,1, 6,1, 8,9, 12,10, 9,12, -9,12, -12,10)
    shape(band, -7,7, 7,7, 8,9, -7,9, edge=None)
    p.line(WHITE, x-4, y+2, x, y+3, x+3, y+2)


def trio_print(p):
    p.box(MOSS, 0,0,75,39)
    p.poly(PAPER, 5,0, 75,0, 75,25, 0,26, edge=None)
    sitter(p, 13,5, BLUE, SLATE, SAGE, PINE, 1)
    sitter(p, 61,5, WHITE, BUFF, RED, WINE, -1)
    for x in (54, 67):
        p.line(BROWN, x,31, x,39, width=2)
    sitter(p, 37,2, TAN, BUFF, BUFF, BROWN, 1)
    p.box(TAN, 26,37,48,39)
    p.line(BROWN, 37,35,37,39, width=2)


def chart(p, x, y, w, h):
    for i in range(5):
        a = x+round((i+.06)*w/5)
        b = x+round((i+.81)*w/5)
        top = y+h-round(h*(.19+i*.14))
        p.box(RED, a,top,b,y+h, edge=WINE)
        p.line(SCARLET, a+1,top+1,b-1,top+1)
    path = (x,y+h*.68, x+w*.23,y+h*.33, x+w*.38,y+h*.42,
            x+w*.63,y+h*.12, x+w*.76,y+h*.2, x+w-2,y)
    p.line(WINE, *path, width=3)
    p.line(SCARLET, *path)
    p.poly(RED, x+w-9,y, x+w,y-2, x+w-3,y+6, edge=WINE)


def accountant(p):
    chart(p, 42,5,31,24)
    p.box(BUFF, 0,30,75,39)
    p.poly(PINE, 0,39, 4,27, 15,21, 26,22, 39,31, 41,39)
    p.poly(WHITE, 12,23, 24,24, 28,39, 21,39)
    p.poly(RED, 19,28, 23,27, 26,38, 24,39)
    p.oval(SKIN, 10,3,32,26)
    p.poly(TAN, 11,13, 18,17, 19,23, 27,24, 19,26, 13,21, edge=None)
    p.poly(SILVER, 10,15, 8,8, 13,3, 23,2, 13,11, 14,18)
    p.poly(SAGE, 8,8, 26,6, 39,10, 32,14, 10,12)
    p.line(MOSS, 12,9, 29,8, 35,10)
    p.line(PINE, 11,12, 32,13, width=2)
    p.line(BROWN, 12,16,32,16)
    for x in (17, 26):
        p.oval(LIGHT, x,14,x+6,19)
        p.line(BLACK, x+4,16,x+4,17)
    p.line(BROWN, 21,21,23,22,26,22,28,21)
    p.line(WHITE, 23,22,26,22)
    p.poly(WHITE, 22,39, 34,30, 54,33, 59,39)
    p.line(OCHRE, 32,36, 44,37)
    p.poly(BLUE, 54,38, 57,26, 71,26, 74,38)
    p.box(WHITE, 59,21,69,27, edge=BLACK)
    for x in (59,64,69):
        p.box(BUFF, x,30,x+2,31)
        p.box(WHITE, x-1,34,x+2,35)
    p.oval(SUN, 35,14,46,26, edge=BRONZE)
    p.line(BRONZE, 43,17,38,17,38,20,43,20,43,23,38,23)
    p.line(BRONZE, 40,15,40,25)


def scales(p):
    p.box(BUFF, 0,31,75,39)
    p.poly(WINE, 11,31, 58,29, 67,32, 66,38, 18,39, 11,36)
    p.box(PAPER, 23,34,64,36, edge=BRONZE)
    p.line(RED, 13,32, 59,31, width=2)
    p.line(SUN, 16,34, 17,37, width=2)
    p.line(BRONZE, 38,5,38,29, width=5)
    p.line(SUN, 37,5,37,29, width=2)
    p.poly(GOLD, 26,31, 29,28, 35,27, 41,27, 47,29, 49,31)
    p.line(GLINT, 31,29,42,29)
    for x in (15,61):
        for s in (-1,1):
            p.line(BRONZE, x,8, x+s*10,21)
        p.line(GOLD, x,8,x,21)
        p.poly(GOLD, x-12,20, x+12,20, x+8,25, x+4,26, x-5,26, x-9,24)
        p.line(GLINT, x-10,21,x+10,21)
        p.line(SUN, x-6,23, x,24, width=2)
    beam = (12,8, 20,6, 31,8, 38,6, 45,8, 56,6, 64,8)
    p.line(BRONZE, *beam, width=4)
    p.line(SUN, *beam, width=2)
    p.oval(SUN, 35,2,41,9, edge=BRONZE)
    p.box(WHITE, 37,3,38,4)


def truce(p):
    p.box(RED, 0,0,75,39)
    p.poly(BLUE, 47,0, 75,0, 75,39, 27,39, edge=None)
    p.poly(BROWN, 6,6, 10,2, 24,15, 19,20)
    p.line(GOLD, 10,6, 20,16, width=2)
    p.poly(SILVER, 18,20, 24,14, 38,38, 27,31)
    p.poly(WHITE, 21,20, 24,17, 37,37, edge=None)
    p.poly(GOLD, 13,23, 27,10, 30,13, 16,25)
    p.line(GLINT, 16,21, 26,12)
    p.poly(SILVER, 51,24, 45,15, 43,3, 50,9, 51,5, 59,19, 56,25)
    p.poly(WHITE, 39,10, 44,13, 49,21, 55,18, 61,9, 72,2, 69,11, 73,8,
           70,17, 65,22, 58,26, 70,31, 64,37, 53,30, 44,27, 40,18, 36,16, 37,12)
    p.line(SLATE, 53,24, 60,22, 67,14, width=2)
    p.line(SILVER, 43,21, 48,26, 57,28, 64,34, width=2)
    p.poly(SUN, 37,13, 31,15, 37,16, edge=BRONZE)
    p.box(BLACK, 39,13,40,14)


def newspaper(p):
    p.box(OCHRE, 0,0,75,39)
    p.poly(BUFF, 1,33, 14,0, 66,6, 72,36, 31,42)
    p.poly(WHITE, 2,39, 9,2, 35,7, 37,39)
    for i in range(6):
        p.line(BROWN, 11-i,10+i*4, 25,13+i*4, width=2)
    p.poly(PAPER, 23,4, 70,0, 75,39, 27,41)
    p.line(BLACK, 26,6, 68,2)
    p.line(BLACK, 28,19, 70,15, width=2)
    # Hand-set block type, kept at least one physical pixel thick at 640.
    letters = ((15,8,14,8,8,15), (9,9,6,6,9,9), (15,6,6,6,6,6),
               (14,9,9,14,10,9), (6,9,9,15,9,9), (8,8,8,8,0,8))
    for i, glyph in enumerate(letters):
        x = round(28*p.x) + i*round(7*p.x)
        y = round((8-i*.58)*p.y)
        for row, bits in enumerate(glyph):
            for col in range(4):
                if bits & (8 >> col):
                    x0 = x+round(col*p.x*1.4)
                    x1 = x+round((col+1)*p.x*1.4)-1
                    y0 = y+round(row*p.y*1.45)
                    y1 = y+round((row+1)*p.y*1.45)-1
                    p.pen.rectangle((x0,y0,x1,y1), BLACK)
    p.box(BLUE, 30,22,52,35, edge=BLACK)
    p.poly(SLATE, 31,31, 31,26, 36,26, 36,23, 39,23, 39,28, 45,28, 45,24, 50,24, 50,31, edge=None)
    p.poly(BLACK, 32,32, 36,30, 39,26, 46,26, 48,30, 51,30, 51,34, 32,34)
    p.box(WHITE, 40,28,44,29)
    for y in range(21,39,4):
        p.line(BROWN, 56,y,70,y-1, width=2)


def stats(p):
    for x in range(7,75,8):
        p.line(MOSS, x,2,x,37)
    for y in range(4,38,6):
        p.line(MOSS, 2,y,73,y)
    p.line(BROWN, 9,3,9,35,69,35, width=2)
    p.poly(BROWN, 6,6,9,1,12,6, edge=None)
    p.poly(BROWN, 67,32,72,35,67,38, edge=None)
    chart(p, 13,5,53,29)


def plan(p):
    p.box(BUFF, 0,0,75,39)
    for x,y,w,h in [(4,6,8,7),(19,1,10,5),(48,7,11,6),(35,24,12,8),(56,22,10,7),(0,31,9,6)]:
        p.poly(PAPER, x,y, x+w,y-3, x+w+2,y+h-3, x+2,y+h, edge=OCHRE)
    p.poly(SAGE, 52,28, 70,23,75,36,56,40, edge=PINE)
    for path in [(11,-3,25,41),(32,-3,46,42),(60,-3,74,42),(-3,22,77,0),(-3,40,78,17)]:
        p.line(BROWN, *path, width=5)
        p.line(OCHRE, *path, width=3)
        p.line(PAPER, *path)
    for x,y in ((7,11),(24,26),(50,29),(15,36),(51,6),(68,20)):
        p.line(OCHRE, x-5,y, x+4,y-2)
    p.oval(BLUE, 46,9,56,19)
    p.line(SILVER, 48,13,51,11,53,11)


def safe(p):
    p.box(PINE, 0,0,75,39)
    p.box(SAGE, 3,2,72,38, edge=BLACK)
    p.box(BLACK, 7,5,36,34, edge=BRONZE)
    p.box(BROWN, 11,9,34,31)
    p.poly(WHITE, 13,28, 14,11, 18,11, 21,14, 30,14, 32,28, edge=BUFF)
    p.poly(OCHRE, 37,5, 64,1, 64,39, 37,34)
    p.box(PINE, 40,6,61,34, edge=BROWN)
    for x in (41,60):
        for y in (7,32):
            p.box(SUN, x,y,x+1,y+1)
    for y in (7,24):
        p.box(GOLD, 64,y,69,y+8, edge=BRONZE)
        p.line(GLINT, 65,y+1,65,y+7)
    p.oval(GOLD, 43,12,58,27)
    p.oval(BRONZE, 46,15,55,24)
    p.oval(SUN, 48,17,53,22)
    p.line(GLINT, 46,16,49,13,53,13)
    p.poly(BUFF, 11,26, 28,18, 33,24, 15,32)
    p.line(RED, 20,22,24,28, width=3)
    p.poly(SKIN, 9,35, 14,26, 21,26, 26,24, 24,29, 16,34)
    p.line(LIGHT, 14,28, 19,27, 21,28, width=2)
    p.line(BROWN, 21,31, 27,29)
    p.poly(WHITE, 5,32,10,29,17,35,12,39)
    p.poly(NAVY, 0,32,7,30,14,39,0,39)


def help_mark(p, pressed):
    p.box(NAVY, 0,0,75,39)
    p.oval(GOLD, 4,1,71,38, edge=BROWN)
    p.oval(NAVY, 10,4,65,35, edge=GLINT)
    path = (24,14,24,11,30,8,44,8,51,11,51,15,38,21,38,24)
    p.line(BRONZE, *path, width=7)
    p.line(BUFF if pressed else WHITE, *path, width=5)
    p.oval(SUN, 33,27,43,32, edge=BROWN)


PRINTS = (trio_print, accountant, scales, truce, newspaper, stats, plan, safe)


def stamp(res, file, frame, pixels, colours):
    """Leave the existing bezels, neighbours, transparency and page inks intact."""
    def nearest(code):
        r, g, b = bytes.fromhex(code)
        def distance(i):
            a, c, d = colours[i]
            return 3*(a-r)**2 + 4*(c-g)**2 + 2*(d-b)**2
        return min(range(1, len(colours)), key=distance)

    lut = list(map(nearest, INKS)) + [0]*(256-len(INKS))
    out = Image.frombytes('L', layout.SPRITES[res][file, frame][:2], pixels)
    for tab in (range(1, 5) if frame == 0 else [frame]):
        if tab >= 121:
            box = (5,3,46,44) if res == '800' else (4,3,38,37)
        else:
            box = trio.tab_box(res, frame, tab=tab, file=file)
        tile = Tile((box[2]-box[0], box[3]-box[1]))
        if tab >= 121:
            help_mark(tile, frame == 122)
        else:
            PRINTS[2*file+tab-1](tile)
        out.paste(tile.image.point(lut), box, out.crop(box).point([0]+[255]*255))
    return out.tobytes()
