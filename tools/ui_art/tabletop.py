# SPDX-License-Identifier: GPL-3.0-or-later
"""Painted still lifes for the optional front end.

Local coordinates are physical pixels before supersampling. All objects, down to the
letterforms and the engraving on the notes, are drawn here without external assets.
"""
import math

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

import enamel
import kit
from sign import marquee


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
    grain = 3*(kit.value_noise(w, h, 2, 2, seed)-.5)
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


def casino(main):
    im = wrap(255*kit.leather(640,480,8,(18,94,23),(4,30,9)))
    rail = Brush(im)
    for inset, col in ((0, '#18100d'), (6, '#705c1f'), (12, '#312b16'), (16, '#ba9c44')):
        rail.rim(col, inset, inset, 640-2*inset, 480-2*inset, 6)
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
    im = wrap(255*kit.wood(640,480,13,(201,142,51),(69,14,12)))
    # A leather writing pad with a gilded edge behind the menu text.
    mat = Brush(im, 310, 253, -3)
    mat.box('#52120f', -151,-119,302,238)
    mat.rim('#c8ac50', -145,-113,290,226,3)
    mat.box('#544919', -131,12,262,96)
    p = Brush(im,52,227,-18)
    p.box('#301610', -100,-182,255,375)
    p.box('#222932', -94,-176,242,362)
    p.rim('#dbb867',-90,-172,234,354,2)
    for k in range(16):
        p.box('#707047',-90,k*22-169,230,.8)
    for k in range(9):
        p.box('#707047',-90,-165+k,1,330)
        p.box('#707047',k*26-70,-170,.8,350)
    p = Brush(im,491,401,-9)
    p.box('#330e0d',-129,-162,258,314)
    p.box('#bd9957',-124,-157,246,293)
    p.box('#e5d98b',-120,-151,240,298)
    for j in range(23):
        p.box('#946840',-100,-131+11*j,132+11*(j%6),1.5)
    cash(Brush(im,128,374,28))
    cash(Brush(im,417,100,76,.63))
    cash(Brush(im,418,83,61,.63))
    glass(Brush(im,69,60,24))
    telephone(Brush(im,570,163,28,.9))
    pen(im, 'office')
    # A banker lamp with a fluted bronze foot and green glass shade.
    p = Brush(im, 111, 201, -18)
    for r, c in [(52,'#140b08'),(49,'#794026'),(45,'#bb7e40'),(42,'#522514'),(28,'#2c1611'),(19,'#d3954d')]:
        p.oval(c,0,0,r)
    p.box('#6f441d',-7,-120,14,120)
    p.box('#e4b163',-5,-120,3,120)
    for y, height, color in [(-144,61,'#140e09'),(-141,56,'#b89445'),(-139,50,'#083e26'),
                             (-133,30,'#077637'),(-129,8,'#6ebf73'),(-93,4,'#ffdc70')]:
        p.box(color,-89,y,178,height)
    # Wine blotter and gilt trim around the portrait recess.
    p = Brush(im)
    p.box('#7c1813',207,36,227,62)
    p.rim('#d6b257',211,40,219,54,3)
    return finish(im,35,True)


# Keep the nib and its cast shadow on the stationery, clear of the live controls.
PENS = {
    'office': (526, 376, 55, .42),
    'missions': (536, 337, 42, .33),
    'short': (547, 276, 19, .46),
}


def pen(image, place):
    p = Brush(image, *PENS[place])
    p.box('#160d07af', -6,-78,22,195)
    p.box('#100b08', -9,-95,18,185)
    p.oval('#100b08',0,-95,9)
    p.box('#6c5646',-6,-95,2,181)
    for y in (-91,-40,-34,68,84):
        p.box('#d6a357',-9,y,18,4)
    p.box('#f5cb73',-2,-90,4,39)
    p.poly('#e8b671',(-7,90),(7,90),(0,116))
    p.box('#7b5022',0,96,1,20)


def reel(p, radius, film=False):
    for k, colour in ((1.08, '#100e13'), (1.03, '#f0c282'), (1, '#805338'), (.94, '#211d20')):
        p.oval(colour, 0, 0, radius*k)
    if film:
        p.oval('#aa8663', 0, 0, radius*.89)
    for i in range(6 if film else 60):
        a = math.tau*i/(6 if film else 60)
        x, y = math.cos(a)*radius, math.sin(a)*radius
        if film:
            p.oval('#36282a', x*.57, y*.57, radius*.23)
        else:
            k = .68 if not i%5 else .8
            p.line('#edcc94', 2 if not i%5 else 1, (x*.89,y*.89), (x*k,y*k))
    if not film:
        p.line('#fff0c9', 4, (-radius*.48,-radius*.36), (0,0), (radius*.34,-radius*.71))
        p.line('#c83626', 2, (-6,-10), (radius*.36,radius*.66))
    p.oval('#a27143', 0, 0, radius*.11)
    p.oval('#ffdb8d', -1, -1, radius*.06)


def setting(page):
    """A different still life per subpage, composed around its live control rectangles."""
    # A desk lit through blinds for setup, green felt for the file and lesson pages.
    if page in ('lessons', 'network', 'load'):
        ground = kit.leather(640,480,51,(23,91,28),(6,30,11))
    else:
        ground = kit.wood(640,480,51,(196,140,50),(65,15,12))
    im = wrap(255*ground)
    p = Brush(im)
    if page == 'load':
        for i in range(5):
            for j in range(4):
                q = Brush(im, 128*i, 124*j)
                q.box('#271512', 0,0,128,124)
                q.box('#10391d' if (i+j)%5 else '#601a17', 3,3,122,118)
                q.rim('#877a40', 6,6,116,112,2)
                q.box('#b69a58', 29,19,70,31)
                q.box('#e9dca3', 33,23,62,23)
                for k in range(3):
                    q.box('#725335', 40,28+6*k,23+(11*i+7*j+9*k)%24,1)
                for y,c in ((74,'#271210'), (70,'#9e6237'), (68,'#f1be71')):
                    q.line(c, 5, (33,y), (36,y+9), (92,y+9), (95,y))
    elif page == 'lessons':
        p.box('#123815', 24,12,592,362)
        p.rim('#c28848', 22,9,596,367,7)
        for i in range(6):
            x = 92+89*i
            p.rim('#b6c5a5', x,258,58,56,1.6)
            p.box('#d3c7a3', x+5,265,17,39)
            p.box('#99b2a0', x+34,265,18,21)
            p.line('#eadab0',2,(x+26,247),(x+26,335))
        p.line('#ec9d75',3,(67,337),(245,337),(245,246),(480,246))
        p.poly('#ec9d75',(479,237),(496,246),(479,255))
        p.box('#e4ddbd', 471,362,59,7)
        p.box('#a64432', 193,357,76,12)
    elif page == 'missions':
        q = Brush(im, 313,222,-8)
        q.box('#d3c583', -280,-203,560,411)
        for x in range(-253,240,36):
            for y in range(-180,180,31):
                q.box('#656457' if (x+y)%5 else '#995944', x,y,29,25)
        for x,y in ((-165,56),(43,121),(146,34)):
            q.line('#8c221c',3,(-118,5),(x,y))
            q.oval('#331310', x+5,y+5,10)
            q.oval('#a52118', x,y,9)
            q.oval('#ffe7b4', x-2,y-3,3)
        pen(im, 'missions')
    elif page == 'details':
        # Leave the wine-coloured blotter clear around the live portrait.
        p.box('#64251d', 17,0,606,480)
        p.rim('#b39449', 32,17,576,446,3)
        p.box('#3b301d', 211,0,218,480)
    elif page in ('gameoptions', 'advanced'):
        # Bakelite radio console and the exposed patch board behind it.
        p.box('#39221489', 15,10,610,462)
        p.box('#712619a0', 15,10,610,136)
        p.box('#817435dc', 15,360,610,112)
        p.box('#17291e', 15,146,610,49)
        p.box('#222635', 15,213,610,27)
        p.box('#635b21', 15,272,610,62)
        p.box('#59120f', 15,334,610,26)
        p.rim('#a5814b', 20,15,600,452,3)
        if page == 'gameoptions':
            for x in range(36,609,12):
                p.box('#c79458',x,193,2,16 if x%60 else 23)
        else:
            for x in (65,118,521,574):
                for y in range(70,400,55):
                    p.oval('#c59961',x,y,14)
                    p.oval('#0c0c0c',x,y,10)
            for x,dx,c in ((65,53,'#9c3922'),(574,-53,'#456c82')):
                p.line(c,7,(x,125),(x-10,202),(x+dx,290))
                p.line('#d5af75',3,(x,345),(x+dx,372),(x+dx,180))
    elif page == 'short':
        # The watch sits on a folded wine and gold travel case.
        case = Brush(im, 101, 244, -8)
        case.box('#681317', -132,-190,264,380)
        case.rim('#c4a641', -128,-186,256,372,5)
        case.box('#6f621f', -121,107,242,61)
        reel(Brush(im,102,257,-24),116)
        pen(im, 'short')
        p.box('#514821',170,36,317,363)
        p.box('#841d15',170,36,317,34)
        p.box('#681611',170,305,317,35)
        for y in (70, 205, 340):
            p.box('#14271b' if y != 205 else '#222639', 180,y,297,37)
            p.box('#cfb362', 180,y+37,297,2)
        p.rim('#c59f61',170,36,317,363,2)
    elif page == 'network':
        p.box('#48120c', 12,16,616,448)
        p.box('#6a5c24', 29,34,582,412)
        p.box('#0a3510', 48,67,544,346)
        p.rim('#b6a162', 18,22,604,436,2)
        for x, angle in ((118,-18),(523,18)):
            telephone(Brush(im,x,232,angle,1.18))
        p.line('#b58c46', 2, (90,105),(206,68),(430,68),(549,105))
    elif page == 'credits':
        p.box('#030303',0,0,640,480)
        for x in (112,528):
            reel(Brush(im,x,88,x),93,True)
        for y in (172,310):
            p.box('#ae8351',0,y,640,18)
            for x in range(3,639,18):
                p.box('#171321',x,y+4,11,10)
        p.poly('#e0af6d49',(105,412),(558,331),(558,470))
        p.box('#cb9655',47,373,76,79)
    elif page == 'hall2':
        p.box('#242118f5', 0,0,640,480)
        for y in (28,124,220,316):
            for x in (16,320):
                p.box(('#312e18', '#35201c', '#202324', '#302b17')[(x//300 + y//96)%4],x,y,297,83)
                p.rim('#b07c35',x+2,y+2,293,79,2)
                for v in (10,72):
                    p.oval('#dcbc76',x+285,y+v,3)
    else:
        raise ValueError(page)
    if page == 'lessons':
        p.box('#472218',0,378,640,102)
        p.box('#827637',0,389,640,57)
        cash(Brush(im,104,446,12,.74))
        glass(Brush(im,521,410,13,.76))
    image = finish(im, 83, page in ('details','gameoptions','advanced','short','missions'))
    if page in ('details', 'gameoptions', 'advanced', 'short'):
        # Supplement the window light with a soft desk lamp on the console.
        y, x = np.mgrid[:480,:640]
        lamp = (1.26 if page == 'details' else 1.05) + .66*np.exp(-((x-362)**2+(y-235)**2)/70000)
        image = Image.fromarray(np.clip(np.asarray(image)*lamp[...,None], 0, 255).astype(np.uint8))
    if page in ('load', 'lessons', 'missions', 'hall2', 'credits'):
        strength = {'credits': .28, 'hall2': .82, 'missions': .73}.get(page, .78)
        image = image.point(lambda v: round(v*strength))
    if page == 'credits':
        image = image.convert('L').convert('RGB')
    return image


def lamplight(scene, page):
    """Keep the middle light and let the wood fall into shadow near the edges."""
    y, x = np.ogrid[-1:1:600j, -1:1:800j]
    gain = np.maximum(.38, 1.1 - .26*(x*x + y*y)**1.55)
    rgb = np.asarray(scene.convert('RGB'))*gain[..., None]
    image = Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8))
    if page == 'main':
        image = image.resize((1920, 1440), Image.Resampling.BICUBIC)
        marquee(Brush(image))
    return image.resize((640, 480), Image.Resampling.LANCZOS)


def menu(page):
    scene = enamel.ART.get('office-' + enamel.OFFICE.get(page, ''))
    if scene is None:
        scene = enamel.ART.get('extension-' + page)
    if scene is not None:
        image = lamplight(scene, page)
    elif page == 'hall1':
        # Raking light on dark, pebbled pavement. Keep the score columns free of bright lines.
        height = kit.value_noise(640,480,18,12,61) + .25*kit.value_noise(640,480,6,5,62)
        slope = height - np.roll(height, (2,1), axis=(0,1))
        stone = kit.value_noise(640,480,57,48,63)
        mineral = np.stack((96-32*stone, 62+24*stone, 40+28*stone), axis=-1)
        im = wrap((.52 + .085*height + .11*slope)[...,None]*mineral)
        p = Brush(im,311,239,27)
        for x,y in [(-280,-110),(276,-40),(258,52),(-200,181)]:
            p.oval('#080506a0',x+12,y+28,26,61)
            p.oval('#0f0c0e',x,y,25,58)
            p.oval('#665654',x-11,y-32,6,14)
            p.oval('#211a1b',x-5,y-25,11,21)
        image = finish(im,37)
    elif page == 'main':
        image = casino(True)
    elif page in ('new', 'page'):
        image = office()
    else:
        image = setting(page)
    # Print for the silver label plates. Bring up the felt and shadow detail
    # without competing with the buttons; compress the highlights on busy desks.
    gain = {'new': .98, 'details': .95, 'short': .91, 'gameoptions': .92,
            'advanced': .78, 'missions': .82, 'load': .88, 'lessons': .91,
            'hall1': .80, 'hall2': .88, 'network': 1.17}.get(page, 1)
    if scene is None:
        image = print_grade(image, page, gain)
    return controls(image, page, scene is not None)


def print_grade(image, page, gain):
    if page == 'main':
        # Keep the sign, gilding and glints bright over the green felt.
        image = image.point(lambda v: min(255, round(.84*v + .42*max(0, v-130))))
    elif page != 'credits':
        image = image.point(lambda v: round(v*gain + 2*(1-v/255)))
    return image


def controls(image, page, studio):
    # Inclusive bottom/right edges, as in ImageDraw.rectangle. The list's
    # first row starts at y=38, five pixels below the top of its well.
    panels = {'new':[(59,195,521,136), (284,36,71,71)], 'gameoptions':[(53,72,537,110)],
              'advanced':[(193,52,253,285)], 'details':[(284,24,71,71)],
              'hall1':[(284,36,71,71),(124,220,71,71),(444,220,71,71)],
              'hall2':[(20+304*i,32+96*j,71,71) for i in range(2) for j in range(4)]}
    if page in ('load','lessons','missions'):
        panels[page] = [(59,33,521,185)]
    d = ImageDraw.Draw(image,'RGBA')
    if studio:
        # Defocus busy props underneath the live type, not the controls themselves.
        for x, y, w, h in panels.get(page, ()):
            box = (x, y, x+w, y+h)
            well = image.crop(box).filter(ImageFilter.GaussianBlur(1.1 if page == 'new' else 2))
            if page == 'new' and w > 71:
                # Smoked glass: the wood goes black, only the sunlit papers come through, dim enough for white type.
                well = well.point(lambda v: round(.62*max(0, v-58)))
            image.paste(well, box)
        if page in ('network', 'credits'):
            d.rounded_rectangle((141, 161, 499, 316), 6, fill=(16, 13, 10, 146))
        if page == 'hall1':
            for x, y, w, h in panels[page]:
                d.rounded_rectangle((x-97, y+66, x+169, y+185), 5, fill=(16,13,10,162))
    elif page in ('gameoptions','details','new','short'):
        d.rectangle((0,0,639,479), fill=(6,5,5,35))
    if page == 'hall2':
        for x, y, w, h in panels[page]:
            d.rounded_rectangle((x+w+6, y+2, x+w+214, y+h-2), 5, fill=(10,8,7,118))
    if page == 'gameoptions':
        for y in (220,262,304):
            d.rounded_rectangle((399,y,577,y+18),4,fill=(31,25,18,135))
    if page in ('load', 'lessons', 'missions'):
        d.rounded_rectangle((209,15,431,32), 5, fill=(31,27,21,140))
    if page == 'details':
        for y in (227,269,311):
            d.rectangle((271,y,368,y+17), fill='#313b40', outline='#cdb891')
    for x,y,w,h in panels.get(page,()):
        # Darker framed wells under live white type, the menu counterpart
        # of the ruled greige fields on the light organiser pages.
        opacity = (185 if page in ('new', 'gameoptions') else 173) if studio else 165
        if studio and page == 'new' and w > 71:
            opacity = 40
        d.rectangle((x,y,x+w,y+h),fill=(16,13,10,opacity),outline='#655641',width=3)
        # Recess the text wells. Portrait mounts keep a raised top edge.
        if w > 71:
            d.line([(x,y+h),(x,y),(x+w,y)],'#43382e',1)
            d.line([(x+3,y+h-3),(x+w-3,y+h-3),(x+w-3,y+3)],'#ab9266',1)
        else:
            d.line([(x,y+h),(x,y),(x+w,y)],'#edce8d',1)
            d.line([(x+3,y+h-3),(x+w-3,y+h-3),(x+w-3,y+3)],'#bf9c68',1)
    return image
