# SPDX-License-Identifier: GPL-3.0-or-later
"""Extra punches for the city controls. Same 100-unit grid and casting process as the book."""

NAMES = set('pause streets roofs tag flip cut aim tracks run hammer eye bin bell federal bat exit'.split())


def draw(g, name, ink, red, ivory):
    paint = g.p.paint
    if name == 'pause':
        for x in (18, 59):
            paint(g.rect(x, 11, x+23, 89, 4), ink)
    elif name == 'streets':
        paint(g.poly([(39, 9), (61, 9), (95, 91), (5, 91)]), ink)
        for y, w, h in [(19, 3, 9), (37, 4, 13), (63, 6, 21)]:
            paint(g.rect(50-w, y, 50+w, y+h), ivory)
    elif name == 'roofs':
        for x, y in [(35, 6), (4, 34), (46, 48)]:
            paint(g.rect(x, y+18, x+50, y+42), ink)
            paint(g.poly([(x-2, y+20), (x+23, y), (x+52, y+20)]), red)
            paint(g.rect(x+10, y+24, x+22, y+35), ivory)
    elif name == 'tag':
        paint(g.poly([(6, 53), (53, 6), (94, 6), (94, 47), (47, 94)]), red)
        paint(g.ellipse(61, 14, 84, 37), ivory)
        paint(g.ellipse(37, 33, 61, 57), ink)
        paint(g.poly([(19, 56), (33, 48), (52, 67), (44, 81)]), ink)
    elif name == 'flip':
        for a in (0, 180):
            paint(g.arc(14, 15, 86, 85, a+4, a+138, 15), ink)
        paint(g.poly([(60, 38), (92, 38), (90, 6)]), red)
        paint(g.poly([(40, 62), (8, 62), (10, 94)]), red)
    elif name == 'cut':
        paint(g.rect(20, 7, 80, 94), ink)
        for x in (28, 58):
            for y in (16, 42, 68):
                paint(g.rect(x, y, x+14, y+14), ivory)
        paint(g.stroke([(7, 90), (93, 10)], 21), ivory)
        paint(g.stroke([(7, 90), (93, 10)], 13), red)
    elif name == 'aim':
        paint(g.ring(50, 50, 38, 27), ink)
        for x, y in ((1, 50), (99, 50), (50, 1), (50, 99)):
            paint(g.line([(x, y), ((x+50)/2, (y+50)/2)], 10), ink)
        paint(g.ellipse(35, 35, 65, 65), red)
    elif name == 'tracks':
        for x, y, dx in ((25, 35, 5), (69, 5, -5)):
            paint(g.ellipse(x-17, y, x+17, y+39), ink)
            paint(g.rect(x-12+dx, y+43, x+12+dx, y+60, 4), red)
    elif name == 'run':
        paint(g.ellipse(56, 3, 80, 27), ink)
        paint(g.stroke([(19, 39), (34, 25), (58, 34), (71, 50), (93, 32)], 11), red)
        paint(g.stroke([(55, 33), (38, 62), (65, 69), (74, 94)], 16), ink)
        paint(g.stroke([(39, 57), (25, 78), (5, 67)], 13), ink)
    elif name == 'hammer':
        paint(g.stroke([(14, 89), (65, 26)], 17), red)
        paint(g.poly([(24, 8), (56, 4), (94, 37), (75, 60), (48, 32), (50, 25)]), ink)
    elif name == 'eye':
        paint(g.poly([(1, 50), (24, 23), (50, 15), (76, 23), (99, 50), (75, 77), (50, 85), (25, 77)]), ink)
        paint(g.ellipse(16, 27, 84, 73), ivory)
        paint(g.ellipse(30, 28, 70, 72), ink)
        paint(g.ellipse(38, 32, 53, 47), ivory)
    elif name == 'bin':
        paint(g.rect(35, 6, 65, 22), ink)
        paint(g.rect(9, 15, 91, 29), red)
        paint(g.poly([(16, 33), (84, 33), (74, 93), (26, 93)]), ink)
        for x in (36, 55):
            paint(g.rect(x, 41, x+9, 82), ivory)
    elif name == 'bell':
        paint(g.ellipse(38, 65, 62, 96), red)
        paint(g.ellipse(41, 3, 59, 26), ink)
        paint(g.ellipse(20, 14, 80, 73), ink)
        paint(g.poly([(22, 37), (78, 37), (93, 78), (7, 78)]), ink)
        paint(g.stroke([(31, 57), (37, 33), (46, 27)], 8), ivory)
    elif name == 'federal':
        paint(g.poly([(12, 9), (88, 9), (88, 66), (50, 94), (12, 66)]), ink)
        paint(g.rect(32, 20, 46, 71), ivory)
        for y, w in ((20, 70), (42, 61)):
            paint(g.rect(40, y, w, y+12), ivory)
    elif name == 'bat':
        paint(g.stroke([(14, 86), (80, 20)], 12), ink)
        paint(g.stroke([(46, 54), (80, 20)], 27), red)
        paint(g.stroke([(6, 78), (22, 94)], 10), ink)
    elif name == 'exit':
        paint(g.rect(6, 10, 60, 90), ink)
        paint(g.rect(18, 21, 49, 79), ivory)
        paint(g.poly([(30, 41), (65, 41), (65, 22), (98, 50), (65, 78), (65, 59), (30, 59)]), red)
