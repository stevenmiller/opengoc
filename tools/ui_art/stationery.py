# SPDX-License-Identifier: GPL-3.0-or-later
"""Stock for the later forms. Text, numbers and portraits are separate live layers."""
import numpy as np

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


def foot(p, w, h, seed):
    """The foot of the open book: the bottom of a newspaper over a tan desk pad, a gold tank watch on a
    plaited strap, two sharpened pencils with their shavings and the brass cap of a pen."""
    import numpy as np
    p.paint(p.full(), kit.leather(w, h, seed, (176, 112, 62), (112, 64, 34)))
    y, x = np.mgrid[:p.ss*h, :p.ss*w].astype(np.float32) / p.ss
    p.tone(.10*np.exp(-((x/w - .55)/.35)**2), 1.0)
    # newspaper, its lower edge rolled under
    sheet = p.poly([(0, 0), (w, 0), (w, .36*h), (w*.5, .39*h), (0, .37*h)])
    p.paint(p.poly([(0, .39*h), (w, .38*h), (w, .44*h), (0, .46*h)]), (150, 40, 44))
    p.shadow(sheet, 0, 2, 3, .45)
    p.paint(sheet, kit.stock(w, h, seed, (234, 230, 216)))
    for col in range(12, w-28, 78):
        for j in range(5):
            yy = 4+j*7
            p.paint(p.rect(col, yy, col+62-(j*13+col) % 19, yy+2), SLATE, .55)
    p.tone(sheet*np.clip((y - .29*h)/(.08*h), 0, 1), -.28)
    # plaited strap with its buckle, then the watch
    strap = p.poly([(0, .50*h), (w*.60, .64*h), (w*.60, .86*h), (0, .78*h)])
    plait = (np.floor((x + y)/6) + np.floor((x - y)/6)) % 2
    p.paint(strap, (118, 84, 46))
    p.tone(strap*(plait - .5)*.22, 1.0)
    p.shadow(strap, 2, 3, 4, .35)
    p.bevel(strap, 2, .4)
    buckle = np.clip(p.rect(w*.555, h*.66, w*.585, h*.90, 1) - p.rect(w*.562, h*.70, w*.578, h*.86), 0, 1)
    p.paint(buckle, kit.brushed(w, h, seed+3))
    case = p.rect(w*.245, h*.40, w*.37, h*.96, 2)
    p.shadow(case, 3, 3, 4, .5)
    p.paint(case, kit.brushed(w, h, seed+1))
    p.bevel(case, 2, .55)
    dial = p.rect(w*.258, h*.48, w*.357, h*.88, 1)
    p.paint(dial, (236, 236, 228))
    p.bevel(1 - dial, 1, .35, inside=dial)
    cx, cy, rx, ry = w*.3075, h*.68, w*.040, h*.17
    for k in range(12):
        t = k*np.pi/6
        p.paint(p.line([(cx + rx*.82*np.sin(t), cy - ry*.82*np.cos(t)), (cx + rx*np.sin(t), cy - ry*np.cos(t))], 1.1), SLATE)
    p.paint(p.line([(cx, cy), (cx - rx*.15, cy - ry*.62)], 1.6), SLATE)
    p.paint(p.line([(cx, cy), (cx + rx*.75, cy - ry*.15)], 1.2), SLATE)
    # two pencils and a little heap of shavings
    for (x0, y0, x1, y1) in ((w*.56, h*.66, w*.88, h*.48), (w*.60, h*.94, w*.76, h*.72)):
        n = np.hypot(x1 - x0, y1 - y0); ux, uy = (x1 - x0)/n, (y1 - y0)/n; px_, py_ = -uy*4.5, ux*4.5
        body = p.poly([(x0 + px_, y0 + py_), (x1 - ux*14 + px_, y1 - uy*14 + py_), (x1 - ux*14 - px_, y1 - uy*14 - py_), (x0 - px_, y0 - py_)])
        p.shadow(body, 2, 3, 3, .4)
        p.paint(body, (138, 92, 52))
        p.bevel(body, 1.5, .5)
        cone = p.poly([(x1 - ux*14 + px_, y1 - uy*14 + py_), (x1, y1), (x1 - ux*14 - px_, y1 - uy*14 - py_)])
        p.paint(cone, (214, 170, 120))
        p.paint(p.poly([(x1 - ux*4 + px_*.3, y1 - uy*4 + py_*.3), (x1, y1), (x1 - ux*4 - px_*.3, y1 - uy*4 - py_*.3)]), (40, 38, 40))
    for k, (sx, sy) in enumerate(((.88, .46), (.905, .52), (.925, .44), (.94, .55), (.895, .58))):
        flake = p.poly([(w*sx, h*sy), (w*sx + 9, h*sy - 4), (w*sx + 12, h*sy + 6), (w*sx + 2, h*sy + 9)])
        p.paint(flake, (190, 146, 98) if k % 2 else (150, 104, 62))
        p.bevel(flake, 1, .5)
    cap = p.rect(w*.845, h*.72, w*1.02, h*1.02, 8)
    p.shadow(cap, 2, -2, 4, .45)
    ys = y/h
    p.paint(cap, np.dstack([np.clip(.35 + .55*np.sin(np.clip((ys - .72)/.3, 0, 1)*np.pi), 0, 1)*c/255 for c in (214, 176, 96)]))


def pad(w, h, seed, role):
    p = kit.Pic(w, h)
    metal = kit.brushed(w, h, seed, *kit.NICKEL)
    shade = kit.SECTION if role != 'case' else (212, 205, 188)
    paper = kit.stock(w, h, seed, shade)
    if role == 'foot':
        foot(p, w, h, seed)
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
            for j in range(6):
                y = h*(.083+j*.0735)
                p.paint(p.rect(3, y, w-3, y+1), SLATE, .24)
            # Shade towards the binding, and the punched hole that opens to the edge.
            for x in range(3, round(.10*w)):
                p.tone(p.rect(x, 3, x+1, h*.50), -.10*(1-x/(.10*w)))
            r = h*.034
            hole = np.maximum(p.circle(.034*w, h*.324, r), p.rect(0, h*.324-r*.42, .034*w, h*.324+r*.42))
            p.paint(np.maximum(p.circle(.034*w, h*.324, r+1.3), hole), kit.RULE, .55)
            p.paint(hole, kit.IVORY)
            # Leave the underlying profile visible through the lower half of the trial note.
            p.a *= 1-p.rect(6, h*.50, w-6, h, 7)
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
