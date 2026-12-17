# SPDX-License-Identifier: GPL-3.0-or-later
"""Paint the vault spread and its controls as one lamplit interior."""
from PIL import Image, ImageDraw

from tabletop import Brush, cash, finish


def dial(p):
    for radius,c in [(39,'#080b0e'),(36,'#998267'),(33,'#27272a'),(29,'#695944'),
                     (27,'#12181b'),(18,'#776650'),(14,'#272125')]:
        p.oval(c,0,0,radius)
    for x,y in ((0,26),(22,13),(22,-13),(0,-26),(-22,-13),(-22,13)):
        p.line('#c29757',4,(0,0),(x,y))
        p.oval('#f8d790',x,y,2)
    p.oval('#967653',0,0,8)
    p.oval('#f4c27d',-2,-2,4)


def room(p, im, k):
    p.box('#0e111c',0,0,693,529)
    p.box('#1a2935',112,132,451,322)
    p.poly('#986235',(103,529),(223,369),(480,369),(635,529))
    for x in range(101,620,44):
        p.poly('#cc8642',(x,529),(250+x*.38,369),(261+x*.38,369),(x+27,529))
    p.box('#25354a',217,146,303,232)
    for x in range(222,500,32):
        for y in range(152,363,24):
            p.box('#141619',x,y,31,23)
            p.box('#344560',x+1,y+1,29,21)
            p.box('#91aac0',x+2,y+2,27,1)
            p.box('#928976',x+9,y+9,12,4)
            p.oval('#100f0b',x+15,y+12,2)
    p.poly('#242629',(519,142),(606,74),(606,481),(519,379))
    p.poly('#252c2b',(113,81),(220,146),(220,378),(113,467))
    for x in range(137,215,14):
        p.box('#131616',x,132,8,306)
        p.box('#81725d',x,136,2,274)
    p.poly('#9ad6f434',(328,159),(378,159),(511,413),(193,413))
    # Counter with a sealed envelope and a bundle of notes.
    for x in (224,403):
        p.box('#25170c',x,352,14,98)
    p.box('#302015',209,350,222,20)
    p.poly('#597c91',(210,350),(432,350),(412,323),(237,323))
    p.line('#b2daef',2,(210,350),(432,350),(412,323))
    p.poly('#e6c795',(243,344),(283,348),(298,333),(254,329))
    p.oval('#941508',270,338,4,2)
    cash(Brush(im,366*k,327*k,80,.39*k))
    p.line('#8e7451',3,(353,0),(353,129))
    p.oval('#ffcc69',353,158,15,11)
    p.poly('#172522',(335,117),(371,117),(403,159),(303,159))
    p.box('#efb350',303,157,100,3)
    # The open door and its wheel are in the foreground.
    p.poly('#101214',(0,0),(167,80),(167,446),(0,529))
    p.poly('#103933',(10,21),(153,91),(153,437),(10,508))
    p.line('#43705c',3,(15,492),(15,32),(148,96))
    for y in (117,357):
        p.box('#977c50',150,y,22,53)
        p.box('#51371d',160,y,7,53)
    dial(Brush(im,76*k,302*k,scale=1.9*k))
    p.box('#0e1015',0,454,693,75)


def paint(w,h,seed,subject):
    im = Image.new('RGB',(3*w,3*h),'#272328')
    k = w/693
    p = Brush(im,scale=k)
    if subject == 'vault':
        room(p,im,k)
    else:
        control(im,w,h,subject)
    image = finish(im,seed).convert('RGBA')
    if seed in (22017,22020,22035,22037,22039,22041,22043,22058,22065):
        ImageDraw.Draw(image).rectangle((0,0,w-1,h-1),outline='#cf3020',width=2)
    if seed in (22018,22021,22059,22066):
        image = Image.blend(image,Image.new('RGBA',(w,h),'#686361'),.55)
    return image


def control(im,w,h,subject):
    s = min(w,h)
    p = Brush(im,w/2,h/2,scale=s/80)
    if subject in ('dial', 'walker', 'ship'):
        # One harbour seen at three distances: watch, traveller, departure.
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
        if subject == 'dial':
            p.oval('#493726',0,-29,7)
            p.oval('#aad9e4',0,-29,4)
            for radius,c in [(30,'#402b1b'),(28,'#dbad5f'),(24,'#faf4d7')]:
                p.oval(c,0,3,radius)
            for x,y in ((0,-18),(-21,3),(21,3),(0,24)):
                p.oval('#302223',x,y,2)
            p.line('#161820',3,(-11,-6),(0,3),(10,-11))
        if subject == 'walker':
            p.oval('#20262e',17,-21,8,10)
            p.box('#192331',4,-27,26,3)
            p.poly('#374357',(0,24),(3,-7),(13,-14),(29,-10),(40,11),(37,41),(4,41))
            p.line('#e0e6de',2,(7,-5),(15,12),(22,-9))
            p.rim('#39231d',-17,5,17,14,3)
            p.box('#863629',-33,11,48,28)
            for x in (-26,5):
                p.box('#bc7949',x,11,4,28)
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
        for r,c in [(29,'#6a502c'),(25,'#d5983d'),(21,'#292125')]:
            p.oval(c,0,-17,r,24)
        p.box('#bc7528',-6,3,12,30)
        p.poly('#deb25b',(-24,40),(-7,26),(7,26),(24,40))
        p.poly('#94601e',(-29,-36),(26,-36),(20,1),(0,14),(-20,0))
        p.poly('#edbe65',(-22,-35),(9,-35),(6,9),(-12,4))
        p.box('#fff4af',-28,-37,55,4)
        p.box('#643729',-28,40,56,11)
    else:
        raise ValueError(subject)
