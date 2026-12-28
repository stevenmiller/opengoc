# SPDX-License-Identifier: GPL-3.0-or-later
"""Table title: approved wordmark, with the hand-cut roman as a fallback."""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

TITLE = Path(__file__).with_name('assets') / 'title-opengoc.png'


def lettering(caps):
    mask = Image.new('L', (1116, 258))
    d = ImageDraw.Draw(mask)

    def path(x, y, start, *parts, ink=255):
        # Alternate straight segments and cubic outlines. Round only after
        # evaluating the curve, on the same threefold grid as the table.
        u, v = start
        pts = [(u, v)]
        for part in parts:
            if len(part) == 2:
                pts.append(part)
            else:
                a, b, c, e, right, bottom = part
                for j in range(1, 25):
                    t = j/24
                    s = 1-t
                    pts.append((u*s**3+3*a*s*s*t+3*c*s*t*t+right*t**3,
                                v*s**3+3*b*s*s*t+3*e*s*t*t+bottom*t**3))
            u, v = pts[-1]
        points = [(round(3*(x+a)), round(3*(y+b))) for a, b in pts]
        d.polygon(points, ink)

    def stem(x, y, height, width=8):
        # A flared foot and head, with a bracket at each join.
        path(x, y, (-5,0), (width+5,0), (width+5,1.5), (width,2,width,3,width,7),
             (width,height-7), (width,height-2,width+1,height-2,width+5,height-1.5),
             (width+5,height), (-5,height), (-5,height-1.5), (0,height-2,0,height-3,0,height-7),
             (0,7), (0,3,0,2,-5,1.5))

    def oval(x, y, swash=False):
        path(x,y,(20,0), (48,-1,47,49,20,49), (-7,49,-7,1,20,0))
        path(x,y,(18,2), (33,1,37,46,22,47), (7,48,2,4,18,2), ink=0)
        if swash:
            path(x,y,(22,3), (6,-14,-21,-2,-14,11), (-11,17,-2,13,-6,8),
                 (-11,4,-11,14,-13,9), (-17,1,1,-10,19,5))
            path(x,y,(19,47), (7,54,-8,52,-14,44), (-6,49,5,50,12,45))

    def bowl(x, y):
        path(x,y,(4,0), (16,0), (39,0,37,26,16,26), (4,26), (4,24),
             (12,24), (27,25,27,2,13,2), (4,2))

    oval(39, 16, True)
    if caps:
        stem(89, 17, 47)
        bowl(89, 17)
        stem(128, 17, 47)
        path(132,17,(0,0), (24,0), (25,11), (23,11), (21,3,20,2,14,2), (0,2))
        path(132,17,(0,23), (10,23), (16,23,16,20,17,16), (18.5,16), (18.5,32),
             (17,32), (16,27,16,25,10,25), (0,25))
        path(132,17,(0,45), (12,45), (21,45,23,42,26,34), (28,34), (25,47), (0,47))
        stem(168, 17, 47, 2)
        stem(198, 17, 47, 2)
        path(168,17,(-2,0), (7,0), (32,34), (32,48), (29,48))
        gx = 216
    else:
        # p, e and n share a wedge serif at the shoulder.
        for x in (86, 153):
            path(x,31,(-4,4), (8,0), (8,32), (0,32), (0,10), (0,6,-1,6,-4,6))
        path(86,31,(0,28), (8,28), (8,42), (8,46,9,46,14,47), (14,49),
             (-5,49), (-5,47), (0,46,0,46,0,42))
        path(86,31,(6,7), (15,-6,31,1,31,15), (31,33,16,38,6,31),
             (6,27), (17,37,24,27,22,14), (21,5,15,0,6,11))
        path(120,31,(28,14), (29,-6,0,-5,0,17), (0,39,22,38,29,23),
             (27,22), (16,36,7,25,8,14))
        path(120,31,(8,12), (8,0,20,-3,20,12), ink=0)
        path(153,31,(6,7), (15,-4,29,-2,29,10), (29,27), (29,31,30,31,33,31),
             (33,33), (17,33), (17,31), (21,31,21,31,21,26), (21,11), (21,1,13,3,6,10))
        path(153,31,(-4,33), (-4,31), (0,31,0,30,0,27), (8,27), (8,30,8,31,12,31), (12,33))
        gx = 192
    # The G is a broad oval with an open beak, a heavy inner spur and
    # a fine flourish swinging out below the following letters.
    path(gx,6,(53,1), (54,22), (52,22), (48,2,31,-3,21,8), (8,19,11,56,26,60),
         (32,62,40,60,43,57), (43,41), (43,36,41,35,34,35), (34,33), (60,33),
         (60,35), (54,35,54,37,54,42), (54,58), (37,66,19,66,8,54),
         (-9,34,4,0,30,0), (42,0,49,8,51,1))
    path(gx,6,(35,61), (62,53,75,81,100,64), (103,62,105,57,101,58),
         (97,60,100,66,102,61), (99,73,78,67,64,62), (50,57,40,58,35,61))
    oval(gx+64,16)
    path(gx+109,16,(35,0), (36,16), (34,16), (28,-7,9,0,9,23), (9,49,26,55,36,33),
         (38,34), (30,59,0,51,0,25), (0,6,14,-5,28,2), (32,4,32,4,34,0))
    return mask


def marquee(p, caps=False):
    if not caps and TITLE.is_file():
        # This is a single alpha mask, not a font. Leave room for the descender above the first button.
        with Image.open(TITLE) as source:
            # Fit the approved mark to the header above the 192-pixel button column.
            mask = source.resize((194*3, 67*3), Image.Resampling.LANCZOS)
            x, y = (p.picture.width-mask.width)//2 - 3, 13*3
            shadow = Image.new('L', p.picture.size)
            shadow.paste(mask, (x+10, y+12))
            p.picture.paste('#090905', (0, 0), shadow.filter(ImageFilter.GaussianBlur(9)))
            p.picture.paste('#fff8df', (x, y), mask)
        return
    mask = lettering(caps)
    x = 384 if caps else 411
    p.picture.paste('#100b08', (x+5, 8), mask.filter(ImageFilter.GaussianBlur(4)))
    p.picture.paste('#fffdf2', (x, 0), mask)
