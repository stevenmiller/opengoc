# SPDX-License-Identifier: GPL-3.0-or-later
"""Order signs. Numeric keys follow reports::VERB_KINDS, not the order of the banks."""

# Background and first pressed frame per category, in reports.rs order. The lawyer's
# toggles denote the two directions of the same decision (law_card::law_cat).
STACKS = (
    (28, 93, (6, 9, 2, 7, 5, 31, 8)),
    (29, 30, (1, 14, 12, 15, 0)),
    (42, 43, (17, 19, 18, 21, 20)),
    (53, 54, (27, 24, 28, 25, 26, 23)),
)
LEGAL = (41, 38, 39, 40)
CRIMES = (17, 18, 19, 20, 21, 23, 24, 25, 26, 27, 28)


def draw(g, key, ink, red, paper):
    def box(x, y, w, h, colour=ink):
        g.p.paint(g.rect(x, y, x+w, y+h), colour)

    def line(points, width=6, colour=ink):
        g.p.paint(g.stroke(points, width), colour)

    def poly(points, colour=ink):
        g.p.paint(g.poly(points), colour)

    def dot(x, y, radius, colour=ink):
        g.p.paint(g.ellipse(x-radius, y-radius, x+radius, y+radius), colour)

    def coin(x, y):
        dot(x, y, 15, red)
        dot(x, y, 9, paper)
        box(x-2, y-7, 4, 14)

    def person(x, y):
        dot(x, y, 13)
        g.p.paint(g.ellipse(x-22, y+14, x+22, y+46), ink)

    def shop():
        box(13, 34, 74, 56)
        box(22, 47, 24, 43, paper)
        box(56, 47, 22, 21, paper)
        poly([(7, 38), (18, 14), (82, 14), (93, 38)], red)
        for x in (32, 59):
            box(x, 14, 9, 24, paper)

    def envelope():
        box(9, 40, 82, 48)
        line([(12, 43), (50, 70), (88, 43)], 5, paper)

    if key == 6:  # premises key
        g.p.paint(g.ring(29, 29, 22, 11), red)
        line([(43, 43), (87, 87)], 12)
        for x in (60, 76):
            line([(x, x), (x+14, x-14)], 8)
    elif key == 9:  # set up a shop
        shop()
        dot(75, 73, 23, paper)
        box(71, 56, 8, 34, red)
        box(58, 69, 34, 8, red)
    elif key == 2:  # run it: ledger and pencil
        box(10, 9, 63, 81)
        for y in range(22, 81, 15):
            box(20, y, 42, 5, paper)
        line([(43, 84), (89, 26)], 16, paper)
        line([(43, 84), (89, 26)], 10, red)
    elif key == 7:  # collection purse
        poly([(30, 30), (12, 65), (16, 89), (84, 89), (88, 65), (70, 30)])
        poly([(30, 8), (70, 8), (62, 26), (38, 26)], red)
        coin(50, 60)
    elif key == 5:  # rate adjustment
        coin(50, 50)
        for x, y, d in ((17, 8, 1), (83, 92, -1)):
            line([(x, y+17*d), (x, y+75*d)], 9)
            poly([(x, y), (x-15, y+25*d), (x+15, y+25*d)])
    elif key == 31:  # outbound freight
        box(12, 37, 46, 30, red)
        line([(12, 40), (58, 65)])
        poly([(4, 70), (96, 70), (78, 90), (20, 90)])
        line([(42, 19), (83, 19)], 8)
        poly([(74, 5), (96, 19), (74, 33)])
    elif key == 8:  # gift
        for x in (35, 65):
            dot(x, 30, 20, red)
        poly([(15, 31), (85, 31), (50, 68)], red)
        line([(6, 66), (28, 83), (70, 83), (94, 64)], 10)
    elif key == 1:  # guard
        poly([(10, 13), (90, 13), (83, 67), (50, 94), (17, 67)])
        poly([(50, 21), (80, 21), (73, 62), (50, 81)], red)
        line([(25, 47), (44, 63), (73, 32)], 8, paper)
    elif key == 14:  # patrol circuit
        line([(20, 52), (20, 20), (80, 20), (80, 80), (20, 80)], 8)
        poly([(5, 45), (35, 45), (20, 70)], red)
        dot(50, 50, 10, red)
    elif key == 12:  # field glasses
        for x in (27, 73):
            box(x-12, 16, 24, 38)
            dot(x, 60, 23)
            dot(x, 60, 15, red)
            dot(x-5, 55, 5, paper)
        box(34, 26, 32, 11)
    elif key == 15:  # new member
        person(31, 33)
        box(72, 26, 9, 42, red)
        box(56, 42, 41, 9, red)
    elif key == 0:  # destination
        dot(34, 29, 24, red)
        poly([(12, 37), (56, 37), (34, 74)], red)
        dot(34, 29, 10, paper)
        line([(34, 81), (82, 81), (82, 37)], 8)
    elif key == 17:  # envelope
        envelope()
        coin(50, 28)
    elif key == 19:  # warning
        poly([(50, 5), (96, 90), (4, 90)], red)
        box(45, 31, 10, 30, paper)
        dot(50, 74, 6, paper)
    elif key == 18:  # demand
        box(31, 10, 38, 80)
        coin(50, 50)
        for x, d in ((3, 1), (97, -1)):
            poly([(x, 30), (x+d*25, 50), (x, 70)], red)
    elif key == 21:  # broken door
        box(16, 9, 64, 83)
        poly([(28, 18), (70, 31), (70, 78), (28, 92)], paper)
        line([(6, 40), (46, 40)], 9, red)
        poly([(38, 23), (62, 40), (38, 57)], red)
    elif key == 20:  # captive
        person(50, 25)
        for y in (50, 64):
            line([(19, y), (81, y+12)], 8, red)
        box(29, 22, 42, 8, red)
    elif key == 27:  # broken pane
        box(10, 9, 80, 82)
        box(16, 15, 68, 70, paper)
        for x, y in ((14, 20), (87, 66), (29, 86), (70, 10), (60, 89)):
            line([(x, y), ((x+32)//2, (y+60)//2), (45, 46)], 5)
        dot(45, 46, 12, red)
    elif key == 24:  # fist
        box(16, 35, 65, 34)
        for x in (16, 33, 50, 67):
            box(x, 12, 14, 29)
        box(20, 72, 56, 19, red)
        line([(89, 36), (65, 54), (48, 42)], 10, red)
    elif key == 28:  # flame
        poly([(12, 64), (26, 23), (40, 42), (58, 4), (87, 61), (78, 85), (37, 94)], red)
        poly([(33, 69), (46, 49), (64, 74), (55, 87), (39, 83)], paper)
    elif key == 25:  # blast
        poly([(9, 17), (43, 34), (65, 4), (66, 36), (96, 29), (76, 56), (94, 79),
              (62, 71), (54, 96), (39, 73), (7, 85), (25, 53)])
        dot(52, 52, 19, red)
    elif key == 26:  # grave marker
        dot(50, 37, 30)
        box(20, 37, 60, 42)
        box(8, 82, 84, 9, red)
        box(46, 23, 8, 45, paper)
        box(33, 36, 34, 8, paper)
    elif key == 23:  # watching from shadow
        poly([(4, 52), (30, 28), (68, 28), (96, 52), (68, 75), (30, 75)])
        dot(50, 51, 19, paper)
        dot(50, 51, 11, red)
        for x in (14, 78):
            box(x, 9, 8, 82)
    elif key == 41:  # official payment
        envelope()
        poly([(10, 35), (50, 7), (90, 35)], red)
    elif key == 38:  # police payroll
        poly([(10, 22), (50, 7), (90, 22), (80, 65), (50, 94), (20, 65)])
        coin(50, 48)
    elif key == 39:  # change course
        line([(17, 84), (17, 51), (38, 26), (75, 26)], 10)
        poly([(64, 6), (90, 26), (64, 46)], red)
        line([(90, 57), (60, 87), (42, 65)], 8, red)
    elif key == 40:  # ballot
        box(8, 46, 84, 43)
        box(19, 53, 62, 7, paper)
        poly([(25, 16), (66, 5), (78, 52), (38, 57)], red)
        line([(40, 31), (51, 40), (63, 18)], 6, paper)
    elif key == 36:  # audit
        for y in (16, 36, 56, 76):
            box(6, y, 44, 6)
        g.p.paint(g.ring(55, 43, 28, 20), red)
        line([(74, 64), (92, 88)], 10)
    else:
        raise ValueError(key)
