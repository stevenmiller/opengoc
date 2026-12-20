# SPDX-License-Identifier: GPL-3.0-or-later
"""Paint the vault spread and its controls as one lamplit interior."""
import numpy as np
from PIL import Image, ImageDraw

import enamel
from tabletop import Brush, cash, finish


def side_wall(p):
    """A return of the deposit boxes, diminishing towards the back of the room."""
    def point(u, v):
        x = 218*u/(.55+.45*u)
        return x, 146 + v*26 + (v*25-115)*(1-x/218)

    def panel(colour, u, v, w, h):
        p.poly(colour, point(u,v), point(u+w,v), point(u+w,v+h), point(u,v+h))

    panel('#26252b', 0,-.25,1,9.6)
    panel('#b88a54', 0,-.22,1,.07)
    panel('#e4c18f', 0,-.12,1,.035)
    for i in range(7):
        u = i/7
        for j in range(9):
            panel('#92948b', u+.004,j+.04,.133,.92)
            panel('#49545a', u+.006,j+.08,.132,.88)
            panel('#646e70', u+.008,j+.09,.124,.81)
            panel('#383432', u+.034,j+.41,.072,.28)
            panel('#ca9a62', u+.034,j+.37,.072,.25)
            panel('#fbe3a9', u+.034,j+.37,.072,.065)
            x, y = point(u+.072,j+.51)
            p.oval('#272328', x, y, 2-i*.17, 2.8-i*.19)
    panel('#c59652', 0,9.05,1,.08)
    p.box('#383131',214,144,6,237)
    p.box('#d5b179',216,144,1,237)


def bundle(p, x, y, tilt):
    """Foreshorten the bill face along the table depth, leaving a visible fore-edge."""
    def at(u, v, z=0):
        return x+u*.86+v*tilt, y+v*.49-u*tilt*.36+z

    def strip(colour, a, b, c, d, z=0):
        p.poly(colour, at(a,b,z), at(c,b,z), at(c,d,z), at(a,d,z))

    strip('#1d2528ad', -26,-10,34,15,10)
    for z in range(10,0,-1):
        strip(('#c5b289','#908b6e','#ede1bb')[z%3], -30,-13,30,13,z)
    strip('#f0e5bd', -30,-13,30,13)
    strip('#425a43', -28,-11,28,11)
    strip('#b9c391', -27,-9,27,9)
    for u in (-23,23):
        for v in (-6,6):
            p.oval('#355343', *at(u,v), 2.4,1.3)
            p.oval('#f7dfad', *at(u,v), 1,.55)
    for u in (-18,8):
        for v in (-6,-3,3,6):
            strip('#70825f', u,v,u+10,v+1)
    p.oval('#365043', *at(0,0), 7,5)
    p.oval('#ded5ad', *at(-1,-2), 2.6,2.4)
    p.poly('#ded5ad', at(-3,-2), at(-5,1), at(-3,1), at(-2,5), at(4,6), at(1,0))
    p.oval('#b3b780', *at(0,6), 4.5,1.1)
    strip('#cca261', -18,-13,-8,13)
    strip('#fae6b5', -17,-13,-9,13)
    p.poly('#ae733a', at(-18,13),at(-8,13),at(-8,13,10),at(-18,13,10))
    p.line('#f6d292', 1, at(-16,13),at(-16,13,10))


def room(p):
    p.box('#29282c',0,0,693,529)
    p.box('#242328',112,132,451,322)
    p.poly('#704627',(103,529),(223,369),(480,369),(635,529))
    for x in range(101,620,44):
        p.poly('#b17f47',(x,529),(250+x*.38,369),(261+x*.38,369),(x+27,529))
    p.box('#292b2e',217,146,303,232)
    for x in range(222,500,32):
        for y in range(152,363,24):
            p.box('#141619',x,y,31,23)
            p.box('#363a3c',x+1,y+1,29,21)
            p.box('#636b69',x+2,y+2,27,1)
            p.box('#686559',x+9,y+9,12,4)
            p.oval('#100f0b',x+15,y+12,2)
    p.poly('#242629',(519,142),(606,74),(606,481),(519,379))
    side_wall(p)
    p.poly('#d1d4cf27',(328,159),(378,159),(511,413),(193,413))
    # Counter with a sealed envelope and a bundle of notes.
    for x in (224,403):
        p.box('#25170c',x,352,14,98)
    p.box('#302015',209,350,222,20)
    p.poly('#597c91',(210,350),(432,350),(412,323),(237,323))
    p.line('#b2daef',2,(210,350),(432,350),(412,323))
    p.poly('#e6c795',(243,344),(283,348),(298,333),(254,329))
    p.oval('#941508',270,338,4,2)
    bundle(p, 385, 330, -.18)
    bundle(p, 327, 331, .21)
    p.line('#8e7451',3,(353,0),(353,129))
    p.oval('#ffcc69',353,158,15,11)
    p.poly('#172522',(335,117),(371,117),(403,159),(303,159))
    p.box('#efb350',303,157,100,3)
    p.box('#0c0c0c',0,454,693,75)


def paint(w,h,seed,subject):
    shot = enamel.ART.get('book-' + subject)
    if shot is not None:
        image = shot.resize((w, h), Image.Resampling.LANCZOS)
        if subject == 'vault':
            # Break up long bands in the shared book palette. A little
            # monochrome grain avoids coloured speckles on the metal.
            grain = np.random.default_rng(seed).normal(0, 3, (h, w, 1))
            rgb = np.asarray(image.convert('RGB')) + grain
            image = Image.fromarray(np.clip(rgb, 0, 255).astype('uint8')).convert('RGBA')
    else:
        im = Image.new('RGB',(3*w,3*h),'#272328')
        if subject == 'vault':
            room(Brush(im, scale=w/693))
        else:
            control(im,w,h,subject)
        image = finish(im,seed).convert('RGBA')
    if subject == 'new_city':
        # A new skyline, not another traveller: lit stone above the quay and
        # a green enamel plus. Keep the watch and ship on the same waterfront.
        if 'tower' in enamel.ART:
            size = round(.90*min(w, h))
            enamel.place(image, 'tower', (w-size)//2-5, 1, size, 2)
        badge = Image.new('RGBA', (120, 120))
        d = ImageDraw.Draw(badge)
        d.ellipse((2, 5, 119, 119), '#162426')
        d.ellipse((2, 1, 115, 114), '#edbd6e', '#513624', 5)
        d.ellipse((11, 10, 106, 105), '#205846', '#fff1b5', 3)
        d.line((28, 58, 90, 58), '#fff7d5', 17)
        d.line((59, 27, 59, 89), '#fff7d5', 17)
        side = round(.38*min(w, h))
        image.alpha_composite(badge.resize((side, side), Image.Resampling.LANCZOS), (w-side-4, h-side-4))
    elif enamel.ART and subject in ('dial', 'ship'):
        name = 'watch' if subject == 'dial' else subject
        size = round(.84*min(w,h))
        enamel.place(image, name, (w-size)//2, (h-size)//2, size, 2)
    if seed in (22017,22020,22035,22037,22039,22041,22043,22058,22065):
        ImageDraw.Draw(image).rectangle((0,0,w-1,h-1),outline='#cf3020',width=2)
    if seed in (22018,22021,22059,22066):
        image = Image.blend(image,Image.new('RGBA',(w,h),'#686361'),.55)
    return image


def cup(p):
    # Dark wood, gilded step frame and a green silk ground.
    p.box('#62301f', -41,-62,82,124)
    for d,c in [(2,'#f2d08a'), (4,'#97633c'), (6,'#ffe397'), (7,'#235353')]:
        p.box(c, -40+d,-60+d,80-2*d,120-2*d)
    for r, c in [(32,'#316561'),(29,'#42756b'),(26,'#538274'),(23,'#7d9982')]:
        p.oval(c, 0,-8,r,r*1.3)
    p.oval('#203734', 1,44,28,4)
    # Weighted plinth and engraved plate.
    p.box('#321e1c', -22,30,44,15)
    p.box('#774126', -20,31,40,11)
    p.box('#c5824d', -19,31,37,2)
    p.box('#ddac5a', -12,34,24,6)
    p.box('#fff5b6', -11,34,21,1)
    p.box('#82502d', -7,37,15,1)
    p.box('#180f0d', -24,42,48,3)
    # Silver-gilt foot, stem and two scrolled handles outside the bowl.
    p.poly('#c58939', (-17,30),(-7,22),(-3,16),(-5,3),(5,3),(4,18),(8,23),(17,30))
    p.poly('#ffffdc', (-13,28),(-4,22),(-2,7),(1,7),(0,23),(5,28))
    for y,rx in ((29,17),(8,7),(4,9)):
        p.oval('#98592c', 0,y,rx,3)
        p.oval('#efbf57', 0,y-1,rx,2)
        p.oval('#fffad3', -rx*.28,y-2,rx*.49,1)
    for sign in (-1,1):
        path = [(sign*x,y) for x,y in ((19,-23),(24,-29),(29,-29),(31,-24),(29,-16),(23,-9),(12,-5))]
        for width,c in ((6,'#704328'),(4,'#e4a345'),(2,'#fff9cd')):
            p.line(c,width,*path)
        p.oval('#ffeda2', sign*25,-27,3)
    # Reflections follow the taper down to the stem.
    for a,b,c in [(-21,21,'#8b522b'),(-20,18,'#d99139'),(-17,13,'#ffd96a'),(-13,-6,'#fffcd9'),
                  (-5,5,'#efbd53'),(5,10,'#b2712b'),(14,17,'#fff3ac')]:
        p.poly(c,(a,-34),(b,-34),(b*.94,-17),(b*.72,-5),(b*.30,4),(a*.30,4),(a*.72,-5),(a*.94,-17))
    for y,v,c in ((-34,6,'#9e5f31'),(-36,5,'#fff2a1'),(-36,3,'#a35d2c')):
        p.oval(c,0,y,22 if v>3 else 19,v)
    p.oval('#f6bd56',0,-35,15,1.8)
    p.line('#fffdde', 2,(-17,-33),(-10,-31),(7,-31))


def control(im,w,h,subject):
    s = min(w,h)
    p = Brush(im,w/2,h/2,scale=s/80)
    if subject in ('dial', 'new_city', 'ship'):
        # One harbour seen at three distances: watch, new city, departure.
        p.box('#89cbdc',-44,-42,88,84)
        p.oval('#feeac0',-16,-22,11)
        for i in range(12):
            x, y = i*8-44, -18+(13*i)%20
            p.box('#334e68',x,y,7,19-y)
            for j in range(y+3,16,6):
                p.box('#7a9ca7',x+2,j,2,3)
        p.box('#255575',-44,17,88,26)
        for i in range(25):
            p.box('#74c1cb',i*17%80-40,19+i*13%20,3+i%8,1)
        if subject == 'new_city':
            for x, y in ((-32, -12), (-18, -22), (-2, -10)):
                p.box('#183547', x, y, 12, 26-y)
                p.box('#c4864a', x, y, 12, 2)
                for row in range(y+5, 24, 6):
                    for col in (2, 7):
                        p.box('#f5dc9c', x+col, row, 3, 3)
        if enamel.ART:
            return  # The lit object is composited over the harbour in paint().
        if subject == 'dial':
            p.oval('#493726',0,-29,7)
            p.oval('#aad9e4',0,-29,4)
            for radius,c in [(30,'#402b1b'),(28,'#dbad5f'),(24,'#faf4d7')]:
                p.oval(c,0,3,radius)
            for x,y in ((0,-18),(-21,3),(21,3),(0,24)):
                p.oval('#302223',x,y,2)
            p.line('#161820',3,(-11,-6),(0,3),(10,-11))
        if subject == 'ship':
            p.poly('#b14034',(-34,6),(38,6),(22,24),(-20,24))
            p.box('#e5e0d4',-19,-6,37,12)
            for x in (-15,-4,8):
                p.box('#922e21',x,-22,7,16)
                p.oval('#697781',x,-27,7,5)
    elif subject in ('deposit','withdraw'):
        p.box('#142b24',-38,-96,76,192)
        p.rim('#968158',-37,-96,74,192,3)
        for i in range(4):
            cash(Brush(im,w*.5,h*(.17+i*.22),82+5*(i%2),s/230))
        a = 1 if subject=='deposit' else -1
        for y,c in [(5,'#1e1312'),(0,'#c32419')]:
            p.poly(c,(-21,y+39*a),(21,y+39*a),(21,y-12*a),(35,y-12*a),
                   (0,y-46*a),(-35,y-12*a),(-21,y-12*a))
        p.line('#ff8461',2,(-32,-12*a),(0,-43*a),(31,-12*a))
    elif subject == 'note':
        p.box('#6d331b',-140,-40,280,79)
        for i in range(18):
            x = i*16-138
            p.box('#eadbb6',x,-23,15,58)
            if i%7 not in (2,6):
                p.box('#0e0a0c',x+9,-23,11,35)
                p.box('#454046',x+10,-23,2,31)
    elif subject == 'disc':
        p.box('#a68d62',-134,-39,119,78)
        for y in range(-35,38,14):
            for j in range(4):
                p.box('#473220',-130,y+j*2,106,.7)
            p.oval('#2c2018',-106+y%23,y+2,4,2)
        for x in (-19,33,82):
            for r,c in [(53,'#1c1624'),(51,'#464342'),(49,'#16151c'),(26,'#26252a'),(17,'#af4829'),(3,'#f5d694')]:
                p.oval(c,x,10,r)
            p.poly('#ffefdc2b',(x,10),(x-41,-12),(x-33,-24))
    elif subject == 'exit':
        p.box('#694422',-133,-39,266,78)
        p.box('#517eaa',-115,-30,230,60)
        p.rim('#b5d1d4',-110,-25,220,50)
        for x in (-70,60):
            p.oval('#355078',x,0,17)
        p.line('#193858',9,(-32,0),(27,0),(8,-17),(28,0),(9,18))
    elif subject == 'trophy':
        cup(p)
    else:
        raise ValueError(subject)
