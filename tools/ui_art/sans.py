# SPDX-License-Identifier: GPL-3.0-or-later
"""Period sans. Paths use cap height or x-height as the unit, positive y down."""
from functools import lru_cache
import math

from PIL import Image, ImageDraw


def arc(cx=.5, cy=.5, rx=.5, ry=.5, start=0, end=360):
    angles = (math.radians(start + (end-start)*i/48) for i in range(49))
    return [(cx + rx*math.cos(a), cy + ry*math.sin(a)) for a in angles]


OVAL = arc()
POST = [(0,0),(0,1)]
SHOULDER = [(0,.35),(.23,.06),(.53,0),(.82,.06),(1,.29),(1,1)]
BOWL = [(0,0),(.53,0)] + arc(.53,.25,.47,.25,-90,90) + [(0,.5)]
SERPENT = [(1,.1),(.72,0),(.26,0),(0,.14),(0,.31),(.17,.41),(.84,.57),(1,.7),(1,.85),(.78,1),(.26,1),(0,.9)]
PATHS = {
    'A': [[(0,1),(.5,0),(1,1)], [(.24,.61),(.76,.61)]],
    'B': [POST, BOWL, [(0,.5),(.5,.5)] + arc(.5,.75,.5,.25,-90,90) + [(0,1)]],
    'C': [arc(start=44,end=316)],
    'D': [POST, [(0,0),(.4,0)] + arc(.4,.5,.6,.5,-90,90) + [(0,1)]],
    'E': [[(1,0),(0,0),(0,1),(1,1)], [(0,.5),(.84,.5)]],
    'F': [[(0,1),(0,0),(1,0)], [(0,.5),(.83,.5)]],
    'G': [arc(start=12,end=319), [(1,.57),(.58,.57)]],
    'H': [POST, [(1,0),(1,1)], [(0,.5),(1,.5)]],
    'I': [[(.5,0),(.5,1)]],
    'J': [[(1,0),(1,.75)] + arc(.5,.75,.5,.25,0,180)],
    'K': [POST, [(1,0),(0,.62)], [(.42,.4),(1,1)]],
    'L': [[(0,0),(0,1),(1,1)]],
    'M': [[(0,1),(0,0),(.5,.75),(1,0),(1,1)]],
    'N': [[(0,1),(0,0),(1,1),(1,0)]],
    'O': [OVAL], 'P': [POST, BOWL], 'Q': [OVAL, [(.6,.68),(1,1)]],
    'R': [POST, BOWL, [(.5,.5),(1,1)]], 'S': [SERPENT],
    'T': [[(0,0),(1,0)], [(.5,0),(.5,1)]],
    'U': [[(0,0),(0,.68)] + arc(.5,.68,.5,.32,180,0) + [(1,0)]],
    'V': [[(0,0),(.5,1),(1,0)]], 'W': [[(0,0),(.23,1),(.5,.24),(.77,1),(1,0)]],
    'X': [[(0,0),(1,1)], [(0,1),(1,0)]], 'Y': [[(0,0),(.5,.53),(1,0)], [(.5,.53),(.5,1)]],
    'Z': [[(0,0),(1,0),(0,1),(1,1)]],
    'a': [[(0,.08),(.16,0),(.73,0),(1,.18),(1,1)],
          [(1,.45),(.22,.45),(0,.6),(0,.87),(.23,1),(.61,1),(1,.81)]],
    'b': [OVAL, [(0,-.46),(0,1)]], 'c': [arc(start=41,end=319)],
    'd': [OVAL, [(1,-.46),(1,1)]], 'e': [arc(start=39,end=351), [(1,.44),(0,.44)]],
    'f': [[(1,-.46),(.58,-.46),(.34,-.32),(.34,1)], [(0,0),(.9,0)]],
    'g': [OVAL, [(1,0),(1,1.12),(.81,1.34),(.23,1.34),(0,1.22)]],
    'h': [[(0,-.46),(0,1)], SHOULDER], 'i': [[(.5,0),(.5,1)], [(.5,-.46),(.5,-.45)]],
    'j': [[(.73,0),(.73,1.17),(.53,1.34),(0,1.34)], [(.73,-.46),(.73,-.45)]],
    'k': [[(0,-.46),(0,1)], [(1,0),(0,.58)], [(.44,.36),(1,1)]],
    'l': [[(.5,-.46),(.5,1)]],
    'm': [POST, [(0,.32),(.1,.08),(.28,0),(.5,.17),(.5,1)], [(.5,.29),(.63,.04),(.83,0),(1,.2),(1,1)]],
    'n': [POST, SHOULDER], 'o': [OVAL], 'p': [OVAL, [(0,0),(0,1.34)]], 'q': [OVAL, [(1,0),(1,1.34)]],
    'r': [POST, [(0,.34),(.39,.05),(.66,0),(1,.03)]],
    's': [[(1,.12),(.7,0),(.25,0),(0,.16),(0,.3),(.27,.46),(.8,.57),(1,.73),(.93,.9),(.72,1),(.2,1),(0,.89)]],
    't': [[(.35,-.38),(.35,.84),(.51,1),(1,1)], [(0,0),(.93,0)]],
    'u': [[(0,0),(0,.74),(.2,.95),(.47,1),(.77,.93),(1,.7)], [(1,0),(1,1)]],
    'v': [[(0,0),(.5,1),(1,0)]], 'w': [[(0,0),(.25,1),(.5,.26),(.75,1),(1,0)]],
    'x': [[(0,0),(1,1)], [(0,1),(1,0)]], 'y': [[(0,0),(.5,1)], [(1,0),(.39,1.19),(.2,1.34),(0,1.34)]],
    'z': [[(0,0),(1,0),(0,1),(1,1)]],
    '0': [arc(.5,.5,.45,.5)], '1': [[(0,.2),(.7,0),(.7,1)]],
    '2': [[(0,.16),(.26,0),(.68,0),(.99,.17),(.93,.42),(0,1),(1,1)]],
    '3': [arc(.43,.24,.53,.24,-160,90), arc(.43,.74,.57,.26,-90,160)],
    '4': [[(.78,1),(.78,0),(0,.67),(1,.67)]],
    '5': [[(1,0),(.1,0),(0,.49)] + arc(.45,.7,.55,.3,-140,154)],
    '6': [arc(.5,.69,.5,.31), [(0,.69),(.15,.2),(.42,0),(.9,.02)]],
    '7': [[(0,0),(1,0),(.29,1)]], '8': [arc(.5,.24,.44,.24), arc(.5,.74,.5,.26)],
    '9': [arc(.5,.31,.5,.31), [(1,.31),(.85,.8),(.58,1),(.1,.98)]],
    '$': [SERPENT, [(.5,0),(.5,1)]],
}


@lru_cache(maxsize=None)
def cut(ch, compact, accented):
    """Fit the shoulders, baseline and tails to the existing cells before inking."""
    scale = 12
    baseline = 6 if compact else 7
    top = 2 if accented and ch.isupper() else 0
    shoulder = 2 if ch.islower() else top
    width = 4 if ch in 'frtkj' else 5
    if ch in 'ilI1':
        width = 3
    height = 8 if compact else 10
    plate = Image.new('L', (width*scale, height*scale))
    pen = ImageDraw.Draw(plate)

    def point(u, v):
        y = shoulder + v*(baseline-shoulder)
        if v < 0:
            y = shoulder + v*shoulder/.46
        if v > 1:
            y = baseline + (v-1)*(height-1-baseline)/.34
        x = .52 + u*(width-1.05)
        return x*scale, (y+.5)*scale

    for path in PATHS[ch]:
        points = [point(*p) for p in path]
        for (x,y), (u,v) in zip(points, points[1:]):
            slope = abs(y-v) / max(.001, math.hypot(u-x,v-y))
            # Add ink mostly to stems; preserve the counters and narrow diagonals.
            weight = (1.12 if compact else 1.18) + (.13 if ch in 'MmWwXxk' else .59)*slope**2
            radius = scale*weight/2
            pen.line((x,y,u,v), 255, round(2*radius))
            for a,b in ((x,y),(u,v)):
                pen.ellipse((a-radius,b-radius,a+radius,b+radius), 255)
    mask = plate.resize((width,height), Image.Resampling.BOX).point(lambda v: 255 if v > 128 else 0)
    rows = [sum(16 >> x for x in range(width) if mask.getpixel((x,y))) for y in range(height)]
    # At five dots a pair of diagonal strokes can close a counter entirely.
    # Snap joins to the grid and leave a single clear row below the dots.
    if ch in 'ij':
        rows[1] = 0
    if ch == 'I':
        rows[top:baseline+1] = [12]*(baseline-top+1)
    if ch == 'l':
        rows[baseline] |= 4
    if ch in 'ilI' and compact:
        rows = [r >> 1 for r in rows]
    if ch == 'A':
        rows[top:baseline+1] = [4, 10] + [10]*(baseline-top-4) + [31, 17, 17]
    if ch == 'M':
        rows[1:baseline] = [27, 27, 21, 21] + [17]*(baseline-5)
    if ch in 'Ww':
        rows[shoulder:baseline+1] = [17] + [21]*(baseline-shoulder-2) + [27, 10]
    if ch == 'm':
        rows[2:4] = [26, 21]
    if ch == 'e':
        rows[baseline-1] = 16 if compact else 24
    if ch == 'a':
        rows[2:5] = [14, 1, 15]
        rows[baseline] = 15
    if ch == 'g':
        if compact:
            rows[5:] = [15, 1, 14]
        else:
            rows[baseline:] = [15, 1, 14]
    if ch == '$':
        rows[:baseline+1] = [4, 15, 20, 14, 5, 30, 4] if compact else [4, 15, 20, 12, 6, 5, 30, 4]
    if ch == 's':
        rows[2:baseline+1] = [15, 16, 14, 1, 30] if compact else [15, 16, 12, 6, 1, 30]
    if ch == 'v':
        rows[2:baseline+1] = [17]*(baseline-4) + [10, 10, 4]
    return tuple(rows)
