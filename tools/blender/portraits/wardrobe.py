# SPDX-License-Identifier: GPL-3.0-or-later
"""Sewn layers for the portrait frame: shoulders, ties, pins and millinery."""
from math import cos, sin, tau

FABRIC = ('27263a', '703d36', '364b63', '45423e', 'b49670', '353132', '3a514f', '784652')
SILK = ('903930', '2c3e67', '3a2026', 'c69049', '602238', '29232a', '326467', '684579')
LINEN = 'f2e7cf'
BRASS = 'edc069'
BLACK = '211b20'
NAVY, HARNESS = '1f2158', '5a3a26'


def jacket(m, k, dress=False, uniform=False):
    cloth = NAVY if uniform else FABRIC[k]
    # The suit runs beyond the crop at the shoulders; keep a rounded
    # sleeve for the smaller, higher sitting. Never cross the next cell.
    if dress:
        shoulders = [(0, 37, 22, 0), (10, 35, 21, 0), (19, 33, 18, 0), (23, 29, 16, 0),
                     (26, 20, 13, 0), (29, 11, 11, 0), (29, .1, .1, 0)]
    else:
        shoulders = [(0, 40, 22, 0), (12, 40, 21, 0), (14, 34, 20, 0), (16, 24, 17, 0),
                     (20, 15, 14, 0), (23, 12, 11, 0), (23, .1, .1, 0)]
    m.loft(cloth, shoulders)
    if uniform:
        return tunic(m, cloth)
    collar_start = len(m.vertices)
    # A gathered neckline or shirt bib, then two folded lapels.
    front = SILK[k] if dress else LINEN
    m.patch([[(-w, y, z), (0, y-1, z), (w, y, z)]
             for w, y, z in [(6, -23, 0), (9, -21, 10), (11, -16, 19)]], front)
    for side in (-1, 1):
        def fold(colour, rows):
            m.patch([[(side*x, y, z) for x, y, z in row] for row in rows], colour)
        if dress and k % 2 == 0:
            m.cord(LINEN, [(0, -25, 5), (side*5, -24, 6), (side*11, -20, 10), (side*14, -13, 16)], 1.3)
            continue
        if not dress:
            fold(LINEN, [[(6, -24, 8), (6.1, -24, 8)], [(2, -23, 14), (10, -22, 14)],
                          [(7, -19, 20), (11, -19, 19)]])
        contrast = BLACK if k in (0, 4, 7) else cloth
        fold(contrast, [[(5, -25, 0), (13, -23, 0)], [(8, -23, 6), (22, -20, 10)],
                        [(11, -19, 15), (15, -18, 13)]])
        fold(contrast, [[(9, -24, 10), (19, -21, 13)], [(11, -20, 20), (12, -19, 20)]])
        if k in (1, 3, 6):
            for j in range(5):
                x = 17 + 4*j
                m.cord('a39880', [(side*x, -22, .1), (side*(x-1), -20, 5), (side*(x-3), -16, 15-.36*(x-17))], .19)
    if dress:
        # A high collar meets the raised neckline; leave the sleeves in place.
        m.vertices[collar_start:] = [(x, y, z*1.28) for x, y, z in m.vertices[collar_start:]]


def tunic(m, cloth):
    """A patrolman's coat buttoned to the neck: stand collar, shield, and the strap from his right shoulder."""
    m.patch([[(-15, -17, 13), (0, -23, 9), (15, -17, 13)], [(-14, -17, 20), (0, -21, 17), (14, -17, 20)]], cloth)
    m.cord(BLACK, [(-15, -17.4, 13), (0, -23.6, 9), (15, -17.4, 13)], .45)
    m.cord(BLACK, [(0, -24, 0), (0, -23.6, 9), (0, -21.6, 17)], .3)
    for z in (1.5, 6):
        m.bead(BRASS, 1.8, -25, z, 1.1, .8, 1.1)
    for side in (-1, 1):
        m.bead(BRASS, side*7, -21.5, 15.5, 1.5, .7, 1.1)
        m.cord(cloth, [(side*19, -12, 15), (side*32, -12, 11)], 1.4)
    m.patch([[(-31, -17, 13), (-26, -18, 14.5)], [(-23, -23, 6), (-18, -24, 8)], [(-15, -25, -1), (-9, -26, 1)]], HARNESS)
    m.bead(BRASS, 21, -23, 5, 3.6, 1.2, 4)
    m.bead('fff0c0', 20.4, -24.4, 5.8, 1.5, .5, 1.7)


def tie(m, k, scarf=False):
    colour = SILK[k]
    if scarf or k in (2, 4):
        for s in (-1, 1):
            m.patch([[(s*1, -26, 11), (s*7, -24, 8)], [(s*2, -27, 12), (s*8, -26, 12)],
                     [(s*1, -25, 13), (s*7, -23, 15)]], colour)
    if scarf or k not in (2, 4):
        m.loft(colour, [(0, 3, 2, -26), (7, 2, 1.6, -25), (12, 1.5, 1, -25)])
        if k % 2 == 0:
            m.cord(BRASS, [(-2, -28, 5), (2, -28, 6)], .38)
    m.bead(BRASS if scarf else colour, 0, -26, 12.1, 2.7, 2.3, 2.7)
    if scarf:
        m.vertices = [(x, y, z*1.29) for x, y, z in m.vertices]


def pin(m, k):
    if k % 3:
        m.bead(BRASS, 15, -25, 8, 1.7, 1.3, 1.8)
        m.bead(SILK[k], 15, -26, 8, 1, 1, 1)
    else:
        for j in range(5):
            m.bead(LINEN, 15 + 1.6*cos(tau*j/5), -25, 8 + 1.6*sin(tau*j/5), 1.2, 1, 1.2)
        m.bead(BRASS, 15, -26, 8, 1, 1, 1)


def hat(m, k, woman=False, uniform=False):
    start = len(m.vertices)  # Mixed miniatures already have the sitter in this mesh.
    styles = ('cloche', 'broad', 'cloche', 'broad', 'cloche', 'broad', 'cloche', 'broad') if woman else (
        'fedora', 'homburg', 'cap', 'fedora', 'homburg', 'fedora', 'cap', 'fedora')
    style = 'uniform' if uniform else styles[k]
    cloth = NAVY if uniform else (SILK if woman else FABRIC)[k]
    band = BLACK if uniform or k % 3 else SILK[(k+3) % 8]
    brim = {'cloche': 23, 'broad': 29, 'fedora': 26, 'homburg': 25, 'cap': 20, 'uniform': 21}[style]
    tilt = (-.21 if k % 4 == 1 else .19) if style == 'broad' else (.045 if k % 2 else -.045)

    def drape(x, y, z, angle):
        edge = max(0, (abs(x)-17)/(brim-17))
        lift = {'cloche': -3, 'broad': .5, 'fedora': 2, 'homburg': 4}.get(style, 0)
        # Tilt the brim but keep the crown over the top of the skull.
        roll = min(1, max(0, (73-z)/12))
        pinch = 0
        if style == 'fedora' and cos(angle) > 0:
            pinch = max(0, 1-abs(abs(x)-9)/6) * max(0, 1-abs(z-73)/10)
        if style == 'uniform' and z > 63:
            # Eight ribs hold the crown out.
            rib = 1 + .035*cos(8*angle)*min(1, (z-63)/6)
            x, y = x*rib, y*rib
        return x, y + pinch*4, z + (x*tilt - 1.35*cos(angle))*roll + edge*edge*lift - pinch*1.6

    # Construct in the milliner's frame. Fit the whole assembly, including
    # the band, visor, flower and badge, before the final sitting transform.
    seat = 54.6 if style != 'cloche' else 53.4
    m.loft(BLACK if uniform else cloth, [(seat, .1, .1, 0), (seat, brim-1, 26, 0),
                                        (seat+1, brim, 27, 0), (seat+2, brim-1, 26, 0),
                                        (seat+2, .1, .1, 0)], drape, 64)
    if style in ('cap', 'uniform'):
        rings = [(seat, 19, 21, 0), (60, 23, 25, -2), (64, 24, 25, -2),
                 (71, 21, 20, 1), (76, 14, 13, 2), (77.4, .1, .1, 2)]
        if uniform:
            # A high flat top, drawn out wide above the band.
            rings = [(seat, 20, 22, 0), (62, 21, 23, 0), (69, 29, 27, -1), (72, 31, 28, 0),
                     (76, 26, 24, 1), (79, 14, 13, 1), (80, .1, .1, 1)]
    elif style in ('broad', 'cloche'):
        rings = [(seat, 23, 23, 0), (62, 22, 23, 0), (70, 19, 20, 0),
                 (75, 14, 16, 0), (78, 8, 9, 0), (78.8, .1, .1, 0)]
    else:
        rings = [(seat, 20, 22, 0), (62, 20, 22, 0), (73, 18, 19, 0),
                 (77, 16, 18, 0), (78.5, 14, 16, 0), (77, 10, 13, 0), (74, 1, 1, 0)]
    m.loft(cloth, rings, drape, 64)
    if style == 'cap':
        m.loft(BLACK, [(54, 16, 6, -22), (55, 18.6, 9, -22), (56.4, 18, 7, -22)], drape)
        m.cord(band, [(0, -28, 58), (0, -27, 64), (0, -20, 71), (0, -10, 76)], .29)
        m.bead(cloth, 0, 0, 77.5, 2.3, 2, 1)
    else:
        w = 23.8 if uniform else 23.2 if woman else 20.3
        m.loft(band, [(seat+1.5, w, 25, -1), (seat+6.2, w, 25, -1)], drape)
        if uniform:
            m.bead(BRASS, 0, -29, 65, 4, 2, 5)
            m.bead('fff0c0', -.6, -30.8, 66, 1.6, .6, 2)
        elif woman:
            for j in range(6):
                m.bead(SILK[(k+4) % 8], -16 + 3*cos(j*tau/6), -23, 60 + 3*sin(j*tau/6), 2, 2, 2)
            m.bead(BRASS, -16, -26, 60, 2, 1, 2)
    # A raised seat leaves the brows clear; the highest comb wave still
    # has to fit under the crown. Keep the cloche low and the caps flared.
    width = .89 if woman else .84 if style in ('cap', 'uniform') else .88
    base = 56.5 if style == 'cloche' else 58.5
    m.vertices[start:] = [(x*width, y*width, base + (z-seat)*.74) for x, y, z in m.vertices[start:]]
    if woman:
        m.fit(woman)


SHEETS = {'suit': jacket, 'dress': lambda m, i: jacket(m, i, dress=True), 'tie': tie,
          'scarf': lambda m, i: tie(m, i, scarf=True), 'pin': pin, 'hat': hat,
          'bonnet': lambda m, i: hat(m, i, woman=True),
          'uniform': lambda m, i: (hat if i == 0 else jacket)(m, 0, uniform=True)}
