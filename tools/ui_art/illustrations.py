# SPDX-License-Identifier: GPL-3.0-or-later
"""Original small-format illustrations. Draw at three times final size, then print as opaque ink."""
from PIL import Image, ImageDraw

import kit
from tabletop import Brush, finish, wrap


INK = '#211718'
BONE = '#fff1cb'
RED = '#a7281e'
SUITS = ['#5f3342', '#233665', '#212733', '#882a2f', '#185454']


def portrait(p, model, hat=True):
    """A publicity photograph in a 40-unit square, origin between the eyes."""
    jacket = SUITS[model % len(SUITS)]
    skin, shade = [('#f3bb80','#ac5936'), ('#c67d4d','#814329'), ('#945535','#5a2c21'),
                   ('#f4cd96','#c58559')][model % 4]
    hair = [INK, '#482114', '#7a4727', '#b39877'][model // 3 % 4]
    p.poly(jacket,(-23,25),(-21,16),(-7,10),(5,9),(21,15),(24,25))
    p.poly(BONE,(-9,10),(0,25),(7,10))
    p.poly(RED,(-4,14),(1,14),(3,25),(-3,25),(-1,17))
    p.line('#ab946a',.7,(-8,11),(-13,16),(-9,16),(-12,18),(-4,25))
    p.line('#100f13',1,(6,11),(10,15),(7,16),(11,18),(5,25))
    p.oval(shade,0,-2,10,12)
    p.oval(shade,9,2,2,3)
    p.poly(skin,(-9,-7),(4,-9),(7,-1),(3,10),(-2,13),(-7,10),(-10,2))
    p.poly(shade,(0,-3),(7,-4),(6,2),(2,2),(-1,6),(-4,5))
    p.line('#ffdda5',1,(-2,0),(-4,4))
    for x in (-7,0):
        p.line(INK,1.3,(x-1,-1),(x+3,-1))
        p.oval(INK,x+1,.6,1)
    p.line('#6e3022',1,(-5,8),(-1,7),(2,7))
    if model % 3 == 1:
        p.poly(hair,(-6,8),(-4,5),(0,5),(4,8),(-2,7))
    p.poly(hair,(-10,-2),(-11,-9),(-6,-14),(4,-15),(11,-9),(9,2),(6,-6),(-4,-9),(-9,-6))
    if model % 5 == 0:
        p.line(INK, 1, (-10,0), (6,0))
        for x in (-6,1):
            p.oval(INK,x,1,3.5)
            p.oval('#a8c6c8',x,1,2.6)
            p.oval(INK,x,1,1)
    if hat:
        p.poly(jacket,(-12,-6),(-8,-15),(7,-17),(12,-7))
        p.line('#b99878',1,(-10,-11),(-8,-15),(3,-16))
        p.line(RED if model%2 else INK,3,(-11,-7),(11,-9))
        p.poly(INK,(-18,-5),(16,-9),(18,-7),(-5,-2))
        p.line('#ccac7d',.7,(-17,-6),(14,-10))
        p.poly('#24130570',(-9,-4),(9,-6),(3,2),(-8,1))


def building(p, model):
    """A shopfront in a 40-unit square centred on the door lintel."""
    brick = ['#994435','#b58753','#476780','#527369'][model%4]
    trim = ['#156474', RED, '#334175', '#235032'][model%4]
    p.box('#797a70',-20,15,40,5)
    p.box('#573a27',-18,-15,36,31)
    p.box(brick,-18,-15,31,30)
    p.box('#edd7ae',-20,-16,38,2)
    if model%5 == 2:
        p.poly('#efdaa3',(-19,-16),(-4,-22),(17,-16))
        for x in range(-16,16,9):
            p.box('#fce0a6',x,-13,3,28)
    elif model%5 == 3:
        p.box('#313340',-20,-9,40,24)
        for x in (-19,-6,7):
            p.poly(brick,(x,-10),(x+12,-17),(x+12,15),(x,15))
            p.box('#f8d577',x+1,-7,10,6)
            p.box('#373749',x+5,-7,1,6)
        p.box('#532d25',-15,-20,4,9)
        p.box('#31202a',-14,4,13,11)
    elif model%5 == 4:
        p.box('#212b3d',-13,-18,22,33)
        for x in range(-11,8,5):
            for y in range(-16,13,6):
                p.box('#a0d3d6' if (x+y)%3 else '#ffdf77',x,y,3,4)
        p.box('#e5d9c6',-15,-20,26,2)
    else:
        for x in range(-16,11,8):
            p.box('#271e20',x,-12,5,8)
            p.box('#eeb967',x+1,-11,2,5)
        p.box('#292528',-15,2,16,11)
        p.box('#cc8c42',-14,3,14,7)
        p.box('#633a28',-8,3,1,8)
        for i in range(8):
            p.poly(trim if i%2 else BONE,(-18+i*4,-2),(-14+i*4,-2),(-15+i*4,3),(-19+i*4,3))
    p.box(INK,4,2,7,14)
    p.box('#beaa76',5,3,4,6)
    p.box('#e4c993',-19,15,33,2)


def snapshot(w,h,seed,subject):
    """Street portraits, with foreground bars, binding cords or cemetery stones."""
    backdrop = [(85,141,171),(42,124,105),(137,65,81),(60,91,147)][seed%4]
    im = wrap(255*kit.brushed(w,h,seed,(193,217,227),backdrop,(37,41,56)))
    k = min(w,h)/40
    p = Brush(im,w/2,h/2,scale=k)
    if subject == 'house':
        building(p,seed)
    elif subject == 'grave':
        p.box('#364332',-20,7,40,14)
        for x,y in [(-17,0),(13,-4),(-2,6)]:
            p.oval('#5c5145',x,y-9,8)
            p.box('#867d6b',x-8,y-9,16,18)
            p.box('#c3b59a',x-8,y-9,13,17)
            p.box('#453b35',x-3,y-11,2,10)
            p.box('#453b35',x-6,y-8,8,2)
            p.box('#605953',x-10,y+8,20,3)
    else:
        if subject == 'trio':
            for x in (-13,13):
                portrait(Brush(im,w/2+k*x,h/2,scale=k*.85),seed+x)
        portrait(p,seed,subject not in ('rope','jail','bare','uniform'))
        if subject == 'uniform':
            p.poly('#192f58',(-11,-5),(-15,-12),(-6,-18),(5,-18),(14,-12),(10,-5))
            p.poly('#080d19',(-12,-7),(12,-7),(6,-3),(-7,-3))
            p.line('#5490b0',.9,(-13,-12),(-6,-17),(5,-17))
            p.oval('#efbb48',-2,-11,2.8,3.5)
        elif subject == 'jail':
            for x in range(-16,18,8):
                p.box('#252529',x,-21,3,42)
                p.box('#97968b',x,-21,.6,42)
        elif subject == 'rope':
            for y in (12,15,18):
                p.line('#c5853f',2,(-20,y),(20,y+1))
                p.line('#f7d48f',.6,(-20,y-1),(20,y))
        elif subject == 'pistol':
            p.poly('#79221ae0',(-20,17),(17,-20),(20,-18),(-16,20))
    return finish(im,seed).convert('RGBA')


def panel(w, h, seed, pressed=False):
    im = wrap(255*kit.brushed(w,h,seed,(223,218,189),(126,145,147),(55,64,71)))
    p = Brush(im)
    p.rim(RED if pressed else INK,1,1,w-2,h-2,2)
    p.line(BONE,1,(2,h-2),(2,2),(w-2,2))
    return im


def tab(w, h, name, seed, pressed):
    im = panel(w,h,seed,pressed)
    k = h/49
    p = Brush(im, w/2, h/2, scale=k)
    if name == 'trio':
        for i, x in enumerate((-22,22,0)):
            portrait(Brush(im,w/2+x*k,h*.54,scale=k*(1.32 if not x else 1.06)),i+1)
    elif name in ('ledger','scales'):
        portrait(Brush(im,19*k,h*.54,scale=1.2*k),10 if name == 'ledger' else 7,False)
        p.line('#282526',1,(-4,-20),(36,-20),(36,21))
    elif name == 'dove':
        p.poly('#71acbd',(-39,-21),(29,-21),(-13,22),(-39,22))
        p.poly('#c87349',(39,-21),(39,22),(-13,22))
        for x,y in [(-29,-3),(-19,-11),(-28,9)]:
            p.oval('#e7d9b688',x,y,11,4)
        for x in (21,29,37):
            p.box('#854126',x,9-x%7,4,18)
    elif name == 'chart':
        for y in range(-16,21,6):
            p.line('#51473a',.7,(-36,y),(36,y))
        for x,top in zip(range(-33,34,12),[8,1,5,-7,-2,-14]):
            p.box('#791713',x,top,9,21-top)
            p.box('#dc4925',x,top,6,21-top)
            p.line('#ffd993',1,(x,20),(x,top),(x+8,top))
        p.line(INK,2,(-36,-4),(-18,-16),(-6,-4),(15,-18),(32,-11))
    elif name in ('plan','gazette'):
        for j in (0,1):
            q = Brush(im,w*(.32+.36*j),h*.55,(-26,14)[j],k)
            q.box(BONE,-21,-20,42,45)
            if name == 'plan':
                for x in range(-19,16,10):
                    for y in range(-18,20,10):
                        q.box('#514b40',x,y,8,8)
                        q.rim('#a8976e',x+1,y+1,5,5)
                q.line(RED,2,(-21,16),(18,-13))
            else:
                q.box(INK,-19,-18,38,6)
                for y in range(-9,21,3):
                    for x in (-18,-5,8):
                        q.box('#504636',x,y,10,1)
                q.box('#73685d',-5,-9,22,12)
    elif name == 'dial':
        for gap,c in enumerate([INK,'#c1ac80','#57534d','#262222','#443832']):
            p.box(c,-33+gap,-20+gap,66-gap*2,40-gap*2)
        p.box('#a29168',-28,-14,3,28)
        p.box('#110f10',-19,-14,43,5)
        p.line('#ccad77',1,(-19,-9),(24,-9))
        slip = Brush(im,w*.30,h*.81,32,k)
        slip.box(BONE,-10,-11,22,27)
        for y in range(-8,14,4):
            slip.box('#6a5843',-8,y,17,1)
    image = finish(im,seed)
    if name in ('ledger','scales','dove','dial'):
        size = int(h*(.94 if name == 'dove' else .86))
        glyph = kit.Pic(size,size)
        kit.pictogram(glyph,name,0,0,size,(39,26,22) if name != 'dial' else kit.BRASS_LIGHT,
                      (158,17,20) if name != 'scales' else kit.BRASS_LIGHT,kit.IVORY)
        mark = glyph.image(threshold=.5)
        x = w-size-4 if name in ('ledger','scales') else (w-size)//2 + round(9*k if name == 'dial' else 0)
        image.paste(mark,(x,(h-size)//2),mark)
    draw = ImageDraw.Draw(image,'RGBA')
    if not pressed:
        draw.rectangle((0,0,w-1,h-1), fill=(23,32,41,32))
    draw.rectangle((0,0,w-1,h-1),outline=RED if pressed else INK,width=2 if pressed else 1)
    return image.convert('RGBA')
