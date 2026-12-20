# SPDX-License-Identifier: GPL-3.0-or-later
"""Stock for the later forms. Text, numbers and portraits are separate live layers."""
import enamel
import kit


SLATE = (69, 66, 59)
RUST = (146, 49, 41)


def merchandise(w, h, kind, state):
    if enamel.ART:
        return enamel.button(('bottle', 'ingots', 'vase')[kind], w, h, 'npb'[state], circular=True)
    p = kit.Pic(w, h)
    shade = (SLATE, RUST, kit.INK_SOFT)[state]
    p.paint(p.ellipse(w*.08, h*.78, w*.93, h*.94), kit.INK, .35)
    if kind == 0:
        p.paint(p.rect(w*.24, h*.23, w*.76, h*.82, 7), shade)
        p.paint(p.rect(w*.41, h*.06, w*.59, h*.29), shade)
        p.paint(p.rect(w*.39, h*.04, w*.61, h*.12, 2), kit.BRASS)
        p.paint(p.rect(w*.25, h*.39, w*.75, h*.69), kit.CARD)
        p.paint(p.circle(w*.5, h*.54, h*.11), kit.BRASS)
    elif kind == 1:
        p.paint(p.rect(w*.1, h*.28, w*.9, h*.78, 4), shade)
        p.paint(p.rect(w*.1, h*.35, w*.9, h*.42), kit.BRASS)
        for i in range(4):
            p.paint(p.circle(w*(.24+i*.17), h*.6, w*.055), kit.CARD)
    else:
        p.paint(p.ellipse(w*.18, h*.26, w*.82, h*.91), shade)
        p.paint(p.rect(w*.37, h*.15, w*.63, h*.34), shade)
        p.paint(p.rect(w*.29, h*.10, w*.71, h*.17), kit.BRASS)
        p.paint(p.rect(w*.19, h*.52, w*.81, h*.60), kit.BRASS)
    return p.image(threshold=.5)


def pad(w, h, seed, role):
    p = kit.Pic(w, h)
    metal = kit.brushed(w, h, seed, *kit.NICKEL)
    shade = kit.SECTION if role != 'case' else (204, 213, 212)
    paper = kit.stock(w, h, seed, shade)
    if role == 'foot':
        p.paint(p.full(), kit.wood(w, h, seed))
        p.paint(p.rect(0, 0, w, .52*h), kit.leather(w, h, seed))
        p.paint(p.rect(0, 0, w, .42*h, 5), paper)
        for x in range(12, w-28, 78):
            for j in range(6):
                y = 5+j*6
                p.paint(p.rect(x, y, x+62-(j*13+x)%19, y+2), SLATE, .48)
        p.paint(p.rect(0, .46*h, w, .49*h), metal)
        for y in (h*.66, h*.83):
            p.paint(p.rect(w*.6, y, w*.92, y+12, 5), SLATE)
            p.paint(p.rect(w*.62, y, w*.90, y+9, 4), metal)
            p.paint(p.rect(w*.64, y, w*.86, y+10), RUST)
        p.paint(p.rect(0, h*.69, w*.44, h*.89, 6), kit.LEATHER_DARK)
        cx, cy = w*.24, h*.76
        p.paint(p.circle(cx, cy, 27), metal)
        p.paint(p.circle(cx, cy, 23), paper)
        p.paint(p.line([(cx-15, cy-7), (cx, cy), (cx+7, cy-18)], 2), SLATE)
    elif role == 'file':
        # Five live rows. Stop the stack short of the separate page keys.
        right = w - round(w*.095)
        for j in range(4, -1, -1):
            top, end = 3*j, round(h*.51) + 5*j
            leaf = p.rect(3+j, top, right-j, end, 5)
            p.paint(leaf, paper)
            p.paint(leaf - p.shrink(leaf, 1), kit.RULE)
            p.bevel(leaf, 2, .35)
        for j in range(5):
            y = round((.145+j*.07)*h)
            p.paint(p.rect(14, y, right-12, y+1), SLATE, .24)
        for x in (w*.16, w*.72):
            p.paint(p.rect(x-5, h*.46, x+5, h*.57, 4), SLATE)
            p.paint(p.rect(x-3, h*.46, x+3, h*.56, 3), metal)
        enamel.stamp(p, 'scales', right*.5-h*.055, h*.415, h*.10)
    elif role == 'front':
        # The site picker has nine possible positions beside the list of directions.
        p.paint(p.rect(0, 0, w, h, 8), metal)
        p.paint(p.rect(3, 3, w-3, h-3, 6), paper)
        for j in range(3):
            for i in range(3):
                x, y = (.04 + .148*i)*w, (.04 + .26*j)*h
                p.paint(p.rect(x, y, x+.138*w, y+.245*h, 2), SLATE, .22)
        for j in range(8):
            y = (.035+j*.094)*h
            p.paint(p.rect(w*.49, y, w-7, y+.085*h), SLATE, .12 if j%2 else .23)
    else:
        base = p.rect(0, 0, w, h, 5)
        p.paint(base, metal)
        p.bevel(base, 2, .45)
        leaf = p.rect(3, 3, w-3, h-3, 3)
        p.paint(leaf, paper)
        p.paint(leaf - p.shrink(leaf, 1), kit.RULE)
        p.bevel(leaf, 1.2, .35)
        if role == 'case':
            for j in range(5):
                y = h*(.19+j*.148)
                p.paint(p.rect(10, y, w-10, y+1), SLATE, .28)
            p.paint(p.rect(w*.06, 4, w*.06+1, h-4), RUST, .4)
            # Leave the underlying profile visible through the lower half of the trial note.
            p.a *= 1-p.rect(6, h*.50, w-6, h, 4)
            # Don't extend the side rails across the final verdict.
            p.a *= 1-p.rect(0, h*.52, w, h)
        else:
            # Carbon-copy stock: edge feed holes, register lines, alternating bands.
            for j in range(1, h//15):
                p.paint(p.circle(6, 15*j, 1.5), SLATE, .45)
            for x in (10, w-9):
                p.paint(p.rect(x, 5, x+1, h-5), RUST, .35)
            for y in range(14, h-10, 32 if w > 240 else 26):
                p.paint(p.rect(11, y, w-9, y+12), SLATE, .065)
            for y in (8, h-9):
                p.paint(p.rect(8, y, w-8, y+1), SLATE, .6)
    return p.image(threshold=.5)
