# SPDX-License-Identifier: GPL-3.0-or-later
"""Painted still lifes for the optional front end and the margins of the desk.

Local coordinates are physical pixels before supersampling. All objects, down to the
letterforms and the engraving on the notes, are drawn here without external assets.
"""
import math

import numpy as np
from PIL import Image, ImageDraw

import kit


class Brush:
    """A rotating local frame on a supersampled canvas (degrees clockwise)."""
    def __init__(self, picture, x=0, y=0, angle=0, scale=1):
        self.picture = picture
        self.d = ImageDraw.Draw(picture, 'RGBA')
        self.x, self.y = x, y
        a = math.radians(angle)
        self.u, self.v = scale * math.cos(a), scale * math.sin(a)
        self.scale = scale

    def point(self, x, y):
        return (round(3 * (self.x + self.u * x - self.v * y)),
                round(3 * (self.y + self.u * y + self.v * x)))

    def line(self, c, width, *pts):
        self.d.line([self.point(*pt) for pt in pts], c, max(1, round(3 * width * self.scale)), joint='curve')

    def poly(self, c, *pts):
        self.d.polygon([self.point(*pt) for pt in pts], c)

    def box(self, c, x, y, w, h):
        self.poly(c, (x, y), (x+w, y), (x+w, y+h), (x, y+h))

    def oval(self, c, x, y, rx, ry=None):
        ry = rx if ry is None else ry
        a, b = self.point(x, y)
        r, s = round(3 * self.scale * rx), round(3 * self.scale * ry)
        self.d.ellipse((a-r, b-s, a+r, b+s), c)

    def rim(self, c, x, y, w, h, width=1):
        self.line(c, width, (x, y), (x+w, y), (x+w, y+h), (x, y+h), (x, y))


def wrap(rgb):
    return Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8)).resize(
        (rgb.shape[1]*3, rgb.shape[0]*3), Image.Resampling.BILINEAR)


def finish(im, seed, slats=False):
    w, h = im.width//3, im.height//3
    y, x = np.mgrid[:h, :w]
    light = 1.12 - .37*((x/w-.57)**2 + (y/h-.49)**2)*4
    if slats:
        light *= .31 + .82*np.clip(2.1*np.cos((y+x*.16)*.057)+.55, 0, 1)
        light += .42*np.exp(-((x-450)**2+(y-64)**2)/15000)
    grain = 22*(kit.value_noise(w, h, 1, 1, seed)-.5)
    rgb = np.asarray(im.resize((w, h), Image.Resampling.BOX))
    return Image.fromarray(np.clip(rgb*light[..., None]+grain[..., None], 0, 255).astype(np.uint8))


def wheel(im, x, y):
    b = Brush(im, x, y)
    b.oval('#070403ad', 26, 19, 155)
    for radius, c in [(152,'#301207'),(145,'#ae5121'),(141,'#773311'),(139,'#dc883c'),
                      (134,'#632408'),(130,'#27130c'),(124,'#ebb861'),(121,'#100a04')]:
        b.oval(c, 0, 0, radius)
    for i in range(36):
        p = Brush(im, x, y, i*10)
        p.poly('#177541' if not i else ('#a22116' if i%2 else '#181216'), (-10,-119),(9,-119),(6,-78),(-6,-78))
        p.line('#bc8f4d', .9, (10,-119),(4,-59))
        p.line('#ffe5a5', 1.7, (0,-114),(0,-108))
    for r, c in [(78,'#482414'),(76,'#dda452'),(73,'#28140a'),(64,'#56210f'),(43,'#150908'),(34,'#c38c46'),(32,'#492210')]:
        b.oval(c, 0, 0, r)
    for angle in range(25,360,90):
        p = Brush(im,x,y,angle)
        p.box('#bd7831', -3, -55, 6, 55)
        p.box('#ffde8f', -2, -55, 1.8, 55)
        p.oval('#964e23', 0, -55, 7)
        p.oval('#ffe4b0', -2, -56, 3)
    for dx, r, c in [(0,19,'#321b0c'),(-3,15,'#ab6a23'),(-6,9,'#dfa446'),(-9,5,'#ffedac')]:
        b.oval(c, dx, dx, r)
    b.oval('#fff6ce', -55,-73,6)


def chips(im, x, y, count, colour):
    b = Brush(im, x, y)
    b.line('#000000b8', 31, (0,2), (count*9,-count*5))
    b.oval('#000000b8',count*9,-count*5,15)
    for j in range(count):
        cy = y - 4*j
        b.oval('#16150f',0,-4*j+3,17,15)
        b.oval(colour,0,-4*j,17,15)
        for a in range(0,360,45):
            q = Brush(im,x,cy,a+j*6)
            q.box('#f1e1a1',-2,-16,4,5)
    b.oval('#f0d7a0',0,-4*j,11,10)
    b.oval(colour,0,-4*j,10,9)
    b.oval('#fff2c0',0,-4*j,4,3)


def cash(p):
    p.box('#00000097',-36,-70,94,177)
    for i in range(12, -1, -1):
        p.box('#322d1d' if i%2 else '#bd9e63',-42,i-84,84,169)
    for k, col in enumerate(('#eedc9b','#335339','#8d9251','#37503b')):
        p.rim(col,-38+3*k,-81+3*k,76-6*k,162-6*k,2)
    for y in (-59,60):
        for x in (-19,19):
            p.oval('#4a522e',x,y,10)
            p.oval('#989350',x,y,7)
            p.oval('#55532d',x,y,4)
    for j in range(13):
        p.line('#666334',.7,(-26,4*j-25),(26,4*j-25))
    p.oval('#434933',0,0,23)
    p.box('#7a4218',-43,-13,86,34)
    p.box('#ac7131',-43,-13,78,28)
    p.box('#d69b50',-41,-13,44,26)


def glass(p):
    for x,y,r,col in [(27,20,72,'#040201b0'),(0,0,67,'#67421e'),(0,0,64,'#dfc399'),
                      (0,0,61,'#8b7046'),(0,0,56,'#2f180e'),(-4,-4,51,'#cf761a'),
                      (-7,-6,48,'#652606'),(-9,-7,45,'#963607'),(-11,-13,39,'#471705')]:
        p.oval(col,x,y,r)
    for x,y in [(-26,-8),(4,-30),(3,0)]:
        p.box('#ffb35865',x,y,27,27)
        p.line('#ffd788',2,(x,y+26),(x,y),(x+27,y))
    p.poly('#fffbdcb0',(-56,-26),(-43,-44),(-26,-51),(-44,-33))
    p.line('#ffffd2',2,(34,39),(48,26),(54,11))


def marquee(p):
    # Condensed, open counters; a second offset pass gives a dimensional sign.
    strokes = {'O':[(2,0),(0,3),(0,19),(2,22),(10,22),(12,19),(12,3),(10,0),(2,0)],
               'P':[(0,22),(0,0),(10,0),(12,2),(12,10),(10,12),(0,12)],
               'E':[(12,22),(0,22),(0,0),(12,0)], 'N':[(0,22),(0,0),(12,22),(12,0)],
               'G':[(12,5),(12,2),(10,0),(2,0),(0,3),(0,20),(2,22),(12,22),(12,12),(6,12)],
               'C':[(12,5),(12,2),(10,0),(2,0),(0,3),(0,20),(2,22),(12,22),(12,17)]}
    for off,col in [(4,'#100c08'),(1,'#886537'),(0,'#fff9db')]:
        for i,ch in enumerate('OPENGOC'):
            x = 191+38*i+off
            p.line(col,7,*[(x+2*u,17+off+2*v) for u,v in strokes[ch]])
            if ch=='E':
                p.line(col,5,(x,38+off),(x+20,38+off))


def casino(main):
    im = wrap(255*kit.leather(640,480,8,(19,99,29),(2,33,11)))
    grid = Brush(im,-36,154,23)
    for j in range(4):
        for i in range(10):
            x,y = 62*i,54*j
            grid.rim('#cba95b',x,y,62,54,2)
            if j:
                grid.oval('#a21b10' if (i+j)%2 else '#141011',x+31,y+27,20)
                grid.poly('#d5b776',(x+31,y+17),(x+38,y+27),(x+31,y+37),(x+24,y+27))
            else:
                grid.rim('#cba95b',x+6,y+7,50,40)
                grid.oval('#cba95b',x+31,y+27,9)
                grid.oval('#143515',x+31,y+27,6)
    wheel(im, 552, 103)
    cash(Brush(im,252,464,32,.82))
    cash(Brush(im,335,469,-9,.82))
    glass(Brush(im,96,421,22,1.08))
    glass(Brush(im,535,384,-19,1.18))
    for x,y,n,c in [(92,87,7,'#b52911'),(122,115,4,'#343859'),(71,127,10,'#cf8b28'),
                    (161,287,4,'#b4781e'),(457,295,7,'#962424'),(410,447,5,'#191c27')]:
        chips(im,x,y,n,c)
    if main:
        marquee(Brush(im))
    return finish(im,10)


def telephone(p):
    """Glossy bakelite with a brass finger stop and a coiled cord."""
    for i in range(33):
        x, y = 64+13*math.sin(i/5), 5*i-46
        p.oval('#110d0d',x,y,7,5)
        p.oval('#62503a',x-2,y-1,4,1)
    for dx, dy, c in [(8,14,'#100601b0'),(0,0,'#0b090a'),(-2,-4,'#282225')]:
        p.oval(c,dx,dy,57,54)
    for r,c in [(42,'#0b090a'),(37,'#b69562'),(34,'#564638'),(21,'#150f10'),(14,'#d7bd8e')]:
        p.oval(c,0,6,r)
    for i in range(10):
        a = math.radians(i*30)
        x,y = 28*math.cos(a),6+28*math.sin(a)
        p.oval('#e9c691',x,y,6)
        p.oval('#130e10',x,y-1,5)
    p.box('#bd925b',13,-11,26,4)
    p.box('#0a0809',-68,-68,136,28)
    p.box('#52423a',-55,-65,110,3)
    for x in (-62,62):
        p.oval('#100d10',x,-49,26)
        p.oval('#392d2b',x-3,-54,20)
        p.oval('#131013',x,-51,19)
        p.oval('#987960',x-10,-66,5,2)


def office():
    im = wrap(255*kit.wood(640,480,13,(209,99,43),(52,16,8)))
    p = Brush(im,52,227,-18)
    p.box('#301610', -100,-182,255,375)
    p.box('#262f29', -94,-176,242,362)
    p.rim('#dbb867',-90,-172,234,354,2)
    for k in range(16):
        p.box('#707047',-90,k*22-169,230,.8)
    for k in range(9):
        p.box('#707047',-90,-165+k,1,330)
        p.box('#707047',k*26-70,-170,.8,350)
    p = Brush(im,491,401,-9)
    p.box('#330e0d',-129,-162,258,314)
    p.box('#bd9957',-124,-157,246,293)
    p.box('#e0ae6f',-120,-151,240,298)
    for j in range(23):
        p.box('#946840',-100,-131+11*j,132+11*(j%6),1.5)
    cash(Brush(im,128,374,28))
    cash(Brush(im,417,100,76,.63))
    cash(Brush(im,418,83,61,.63))
    glass(Brush(im,69,60,24))
    telephone(Brush(im,570,163,28,.9))
    pen(Brush(im,560,365,35,1.25))
    # A banker lamp with a fluted bronze foot and green glass shade.
    p = Brush(im, 111, 201, -18)
    for r, c in [(52,'#140b08'),(49,'#794026'),(45,'#bb7e40'),(42,'#522514'),(28,'#2c1611'),(19,'#d3954d')]:
        p.oval(c,0,0,r)
    p.box('#6f441d',-7,-120,14,120)
    p.box('#e4b163',-5,-120,3,120)
    for y, height, color in [(-144,61,'#140e09'),(-141,56,'#b89445'),(-139,50,'#083e26'),
                             (-133,30,'#077637'),(-129,8,'#6ebf73'),(-93,4,'#ffdc70')]:
        p.box(color,-89,y,178,height)
    return finish(im,35,True)


def pen(p):
    p.box('#160d07af', -6,-78,22,195)
    p.box('#100b08', -9,-95,18,185)
    p.oval('#100b08',0,-95,9)
    p.box('#6c5646',-6,-95,2,181)
    for y in (-91,-40,-34,68,84):
        p.box('#d6a357',-9,y,18,4)
    p.box('#f5cb73',-2,-90,4,39)
    p.poly('#e8b671',(-7,90),(7,90),(0,116))
    p.box('#7b5022',0,96,1,20)


def desk_surface(w, h):
    im = wrap(255*kit.wood(w,h,21,(179,77,28),(49,18,8)))
    mat = Brush(im,60,44,1)
    mat.box('#281810',0,0,w-126,h-105)
    mat.box('#843c23',3,3,w-132,h-111)
    mat.rim('#d09355',11,11,w-148,h-127,2)
    mat.box('#69502c',15,15,w-156,h-134)
    pad = Brush(im,50,436,8)
    pad.box('#281812',-74,-210,152,442)
    pad.box('#d1b47a',-73,-214,145,431)
    for i in range(27):
        pad.box('#8c7662',-68,15*i-194,136,.8)
    pen(Brush(im,55,477,-13,1.6))
    glass(Brush(im,48,138,11))
    cash(Brush(im,739,19,71,1.3))
    for i, c in enumerate(('#a43124','#252434','#d39840')):
        chips(im,124+i*43,74,8-i,c)
    telephone(Brush(im,961,23,22,1.15))
    glass(Brush(im,984,218,29,1.15))
    # A hotel fob and a fan of keys hanging over the right edge of the blotter.
    fob = Brush(im,968,333,17)
    fob.box('#171412',-16,-54,42,85)
    fob.box('#9c7550',-20,-59,40,84)
    fob.rim('#3a2b1d',-17,-56,34,76,2)
    fob.oval('#4e2317',0,-28,12,19)
    fob.oval('#ddb86a',0,-28,8,14)
    for angle, length in [(-32,123),(-12,158),(7,139),(24,120)]:
        key = Brush(im,956,394,angle)
        for dx,dy,c in [(7,9,'#100907b0'),(0,0,'#57401e'),(-2,-2,'#c59a52')]:
            key.oval(c,dx,dy,16,21)
            key.box(c,dx-5,dy,10,length)
            for j in (0,10,16):
                key.box(c,dx+4,dy+length-23+j,10-j%7,6)
        key.line('#ffe19c',2,(-5,14),(-5,length-3))
        key.oval('#352018',-2,-8,6)
    p = Brush(im,955,370)
    p.oval('#211b15',0,0,24)
    p.oval('#e5ca8b',0,0,22)
    p.oval('#402510',0,0,18)
    # Watch on its strap and loose drawing pencils along the lower edge.
    watch = Brush(im,309,719,-5)
    watch.box('#190e0b',-223,-22,446,44)
    watch.rim('#975837',-219,-18,438,36)
    for i in range(7):
        watch.oval('#634831',i*17-196,0,3)
    for r,c in [(47,'#25140b'),(44,'#d59949'),(42,'#69421b'),(39,'#ffeaad')]:
        watch.oval(c,0,0,r)
    for a in range(0,360,30):
        q = Brush(im,309,719,a)
        q.line('#231711',2,(0,35),(0,29))
    watch.line('#170d09',3,(-16,-19),(0,0),(28,-9))
    for i in range(2):
        q = Brush(im,747,716+35*i,-9+12*i)
        q.box('#3e2114',-180,-10,360,20)
        q.box('#c17628',-180,-7,360,8)
        q.poly('#edbd81',(-180,-10),(-211,0),(-180,10))
        q.poly('#100d09',(-203,-3),(-213,0),(-203,3))
    return finish(im,24)


def menu(page):
    if page.startswith('hall'):
        # Raking light on dark, pebbled pavement. Keep the score columns free of bright lines.
        height = (kit.value_noise(640,480,9,5,61) + .5*kit.value_noise(640,480,4,3,62))
        slope = height - np.roll(height, (2,1), axis=(0,1))
        im = wrap(np.clip(.65*height + 1.75*slope,.1,1.28)[...,None]*np.array((94,72,55)))
        p = Brush(im,311,239,27)
        for x,y in [(-280,-110),(276,-40),(258,52),(-200,181)]:
            p.oval('#080506a0',x+12,y+28,26,61)
            p.oval('#0f0c0e',x,y,25,58)
            p.oval('#665654',x-11,y-32,6,14)
            p.oval('#211a1b',x-5,y-25,11,21)
        image = finish(im,37)
    else:
        image = casino(page=='main') if page in ('main','load','lessons') else office()
    panels = {'new':[(58,194,522,138), (284,36,71,71)], 'gameoptions':[(53,73,538,119)],
              'advanced':[(193,52,255,289)], 'details':[(284,20,71,71)],
              'hall1':[(284,36,71,71),(124,220,71,71),(444,220,71,71)],
              'hall2':[(20+304*i,32+96*j,71,71) for i in range(2) for j in range(4)]}
    if page in ('load','lessons','missions'):
        panels[page] = [(59,33,522,187)]
    d = ImageDraw.Draw(image,'RGBA')
    if page in ('gameoptions','details','new','short'):
        d.rectangle((0,0,639,479), fill=(9,4,2,48))
    if page == 'gameoptions':
        for y in (220,262,304):
            d.rounded_rectangle((399,y,577,y+18),4,fill=(18,10,7,145))
    if page == 'details':
        for y in (227,269,311):
            d.rectangle((271,y,368,y+17),outline='#ebd5af')
    for x,y,w,h in panels.get(page,()):
        d.rectangle((x,y,x+w,y+h),fill=(8,5,2,138),outline='#5c4b35',width=3)
        d.line([(x,y+h),(x,y),(x+w,y)],'#edce8d',1)
        d.line([(x+3,y+h-3),(x+w-3,y+h-3),(x+w-3,y+3)],'#bf9c68',1)
    return image
