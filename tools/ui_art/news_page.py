# SPDX-License-Identifier: GPL-3.0-or-later
"""Typeset an invented front page as a picture for the paper in tab_models.py. NumPy only.

Everything is drawn: the capitals, the rules, lines of letter-like marks that spell
nothing, and the halftone of a photograph handed in by the caller. One unit is one
printed pixel of the 800 book, so a line of type every two units still reads as type.
"""
import numpy as np

SCALE = 20                                      # texture pixels for each unit
INK = np.array((.105, .085, .075))
PAPER = np.array((.955, .922, .83))
AGED = np.array((.84, .73, .54))

# Bracketed slab capitals, 8 high. Thick stems, thin joins and flat serifs.
CAPS = {
    'N': (7.4, [((0, 0), (3, 0), (3, .7), (2.2, 1), (2.2, 7), (3, 7.3), (3, 8), (0, 8), (0, 7.3), (.8, 7), (.8, 1), (0, .7)),
                ((4.6, 8), (7.4, 8), (7.4, 7.3), (6.6, 7), (6.6, 0), (5.7, 0), (5.7, 7), (4.6, 7.3)),
                ((1, 8), (3, 8), (6.6, 1.5), (6.6, 0), (5.3, 0), (1, 7))]),
    'E': (6.3, [((0, 0), (6.1, 0), (6.3, 2.5), (5.6, 2.5), (4.9, .8), (2.5, .8), (2.5, 7.2), (4.7, 7.2), (5.3, 5.7),
                 (6, 5.7), (5.8, 8), (0, 8), (0, 7.3), (.8, 7), (.8, 1), (0, .7)),
                ((2.4, 3.6), (3.8, 3.6), (4, 2.7), (4.5, 2.7), (4.5, 5.4), (4, 5.4), (3.8, 4.5), (2.4, 4.5))]),
    'W': (10.4, [((0, 8), (3.2, 8), (3.2, 7.3), (2.5, 7), (3.9, 2.4), (4.5, 4.2), (3.9, 6.4), (5.6, 6.4), (7.3, 2.5),
                  (8.3, 7), (7.5, 7.3), (7.5, 8), (10.4, 8), (10.4, 7.3), (9.6, 7), (7.5, 0), (6.6, 0), (5, 4.4),
                  (3.4, 0), (2.5, 0), (.7, 7), (0, 7.3))]),
}
S_SPINE = [(5.2, 5.9), (4.7, 7), (3.2, 7.45), (1.7, 7), (1.15, 5.9), (1.7, 4.8), (3.1, 4.1), (4.6, 3.3), (5.1, 2.1),
           (4.5, .95), (2.9, .5), (1.2, 1), (.7, 2.3)]


def spline(points, steps=12):
    p = np.asarray(points, float)
    p = np.vstack([p[:1], p, p[-1:]])
    t = np.linspace(0, 1, steps, endpoint=False)[:, None]
    out = [.5*(2*b+(c-a)*t+(2*a-5*b+4*c-d)*t*t+(3*b-a-3*c+d)*t**3) for a, b, c, d in zip(p, p[1:], p[2:], p[3:])]
    return np.vstack([*out, p[-1:]])


class Page:
    """Ink coverage, 0 to 1. Units run right and down from the top left corner."""
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.ink = np.zeros((round(h*SCALE), round(w*SCALE)), np.float32)

    def box(self, x0, y0, x1, y1, weight=1.):
        a, b, c, d = (max(0, round(v*SCALE)) for v in (y0, y1, x0, x1))
        self.ink[a:max(a+1, b), c:max(c+1, d)] = weight

    def polygon(self, points, weight=1.):
        p = np.asarray(points, float)*SCALE
        lo, hi = np.floor(p.min(0)).astype(int), np.ceil(p.max(0)).astype(int)+1
        lo, hi = np.maximum(lo, 0), np.minimum(hi, (self.ink.shape[1], self.ink.shape[0]))
        if (hi <= lo).any():
            return
        y, x = np.mgrid[lo[1]:hi[1], lo[0]:hi[0]]+.5
        inside = np.zeros(x.shape, bool)
        for (ax, ay), (bx, by) in zip(p, np.roll(p, -1, 0)):
            if ay != by:
                inside ^= ((ay > y) != (by > y)) & (x < (bx-ax)*(y-ay)/(by-ay)+ax)
        view = self.ink[lo[1]:hi[1], lo[0]:hi[0]]
        view[inside] = weight

    def stroke(self, points, widths, weight=1.):
        p = np.asarray(points, float)
        way = np.gradient(p, axis=0)
        way /= np.linalg.norm(way, axis=1)[:, None]+1e-9
        side = np.stack([-way[:, 1], way[:, 0]], 1)*np.asarray(widths)[:, None]/2
        for i in range(len(p)-1):
            self.polygon([p[i]-side[i], p[i+1]-side[i+1], p[i+1]+side[i+1], p[i]+side[i]], weight)

    def heading(self, word, x, y, height, gap=.55):
        """Set `word` with its cap line at y. Returns the width used."""
        k, start = height/8, x
        for letter in word:
            if letter == 'S':
                path = spline(S_SPINE)
                t = np.linspace(0, 1, len(path))
                width = .55+1.65*np.exp(-((t-.5)/.17)**2)+.55*np.exp(-((t-.12)/.1)**2)+.55*np.exp(-((t-.88)/.1)**2)
                self.stroke([(x+u*k, y+(8-v)*k) for u, v in path], width*k)
                for wedge in (((5.1, 8.05), (5.65, 8.05), (5.65, 5.3), (4.9, 5.7)), ((.25, -.05), (.8, -.05), (1, 2.3), (.25, 2.8))):
                    self.polygon([(x+u*k, y+(8-v)*k) for u, v in wedge])
                wide = 5.9
            else:
                wide, shapes = CAPS[letter]
                for shape in shapes:
                    self.polygon([(x+u*k, y+(8-v)*k) for u, v in shape])
            x += (wide+gap)*k
        return x-start-gap*k

    def line(self, x0, x1, y, size, rng, weight=.86, stop=None):
        """One line of words. The marks have stems, bowls and tails but are no alphabet."""
        x, end = x0, x1 if stop is None else stop
        pitch = size*.50
        while x < end-pitch:
            for _ in range(rng.integers(2, 9)):
                if x > end-pitch*.8:
                    break
                kind = rng.integers(0, 6)
                stem, thin, low = size*.17, size*.11, y
                top = y-size*(1.42 if kind in (1, 4) else 1.)
                self.box(x, top, x+stem, low+(size*.4 if kind == 3 else 0), weight)
                if kind != 4:
                    right = x+pitch*.74
                    self.box(x, y-size, right, y-size+thin, weight)
                    if kind in (0, 3, 5):
                        self.box(x, low-thin, right, low, weight)
                    if kind != 5:
                        self.box(right-stem*.85, y-size, right, low, weight)
                x += pitch*(.55 if kind == 4 else 1)
            x += pitch*.62

    def column(self, x0, x1, top, bottom, pitch, rng):
        y, i = top+pitch, 0
        while y < bottom:
            last = rng.random() < .13
            self.line(x0+(pitch*.55 if i == 0 else 0), x1, y, pitch*.50, rng, stop=x0+(x1-x0)*rng.uniform(.35, .8) if last else None)
            y, i = y+pitch, 0 if last else i+1


def halftone(photo, size):
    """A coarse press screen at 45 degrees over a greyscale photograph (rows from the top)."""
    h, w = (round(v*SCALE) for v in (size[1], size[0]))
    y, x = np.mgrid[0:h, 0:w]
    grey = photo[(y*photo.shape[0]//h), (x*photo.shape[1]//w)]
    cell = SCALE*.42
    screen = .5+.25*(np.cos((x+y)*np.pi/cell)+np.cos((x-y)*np.pi/cell))
    dark = 1-grey
    return np.clip(.35*dark+.65*np.clip((dark-screen)*3+.5, 0, 1), 0, 1)*.93


def cloth(shape, rng, cells):
    """Smooth noise by bilinear enlargement."""
    small = rng.random((cells+2, cells+2))
    y, x = (np.linspace(0, cells, n) for n in shape)
    iy, ix = y.astype(int), x.astype(int)
    fy, fx = (y-iy)[:, None], (x-ix)[None]
    a, b, c, d = (small[iy+j][:, ix+i] for j, i in ((0, 0), (0, 1), (1, 0), (1, 1)))
    return (a*(1-fx)+b*fx)*(1-fy)+(c*(1-fx)+d*fx)*fy


def stock(ink, rng):
    """Ink on wood-pulp paper: fibres, blotches, and yellowing that starts at the edges."""
    h, w = ink.shape
    y, x = np.linspace(0, 1, h)[:, None], np.linspace(0, 1, w)[None]
    edge = np.minimum(np.minimum(x, 1-x)*w, np.minimum(y, 1-y)*h)/SCALE
    age = np.clip(.12+.45*np.exp(-edge/1.8)+.34*(cloth((h, w), rng, 5)-.45), 0, 1)[..., None]
    paper = PAPER*(1-age)+AGED*age
    paper = paper*(1+.055*(cloth((h, w), rng, 90)-.5)+.05*(rng.random((h, w))-.5))[..., None]
    soak = (ink*(.93+.07*cloth((h, w), rng, 140)))[..., None]
    return np.clip(paper*(1-soak)+INK*soak, 0, 1)


def front(w, h, photo, small):
    """Heading, rules, a photograph across two columns and three columns of type."""
    rng, page = np.random.default_rng(1927), Page(w, h)
    m, pitch = 1.7, 2.35 if small else 2.
    page.box(m, 1.2, w-m, 1.45)
    page.line(m, m+7, 2.75, .62, rng)
    page.line(w-m-7, w-m, 2.75, .62, rng)
    wide = Page(60, 12).heading('NEWS', 0, 0, 8.2)
    page.heading('NEWS', (w-wide)/2, 3.7, 8.2)
    page.box(m, 12.75, w-m, 13.15)
    page.box(m, 13.45, w-m, 13.6)
    page.line(m+1.5, w-m-1.5, 16., 1.45, rng, 1.)     # the banner under the title
    page.box(m, 17., w-m, 17.12)
    c = (w-2*m+.9)/4
    left = m+2*c
    pw, ph = 2*c-.9, 15.5
    a, b = round(18.2*SCALE), round(m*SCALE)
    tone = halftone(photo, (pw, ph))
    page.ink[a:a+tone.shape[0], b:b+tone.shape[1]] = tone
    for x0, y0, x1, y1 in ((m, 18.2, m+pw, 18.35), (m, 18.05+ph, m+pw, 18.2+ph), (m, 18.2, m+.15, 18.2+ph),
                           (m+pw-.15, 18.2, m+pw, 18.2+ph)):
        page.box(x0, y0, x1, y1)
    page.line(m, m+pw, 19.6+ph, .8, rng)
    for i in range(4):
        x = m+i*c
        page.column(x, x+c-.9, 17.4 if i > 1 else 20.4+ph, h-.8, pitch, rng)
        if i > 1 or i == 1:
            page.box(x-.52, 17.6 if i > 1 else 20.6+ph, x-.38, h-1, .8)
    assert left < w
    return stock(page.ink, rng)


def inside(w, h, seed, small):
    """A following page: a short heading over close columns, with an advertisement."""
    rng, page = np.random.default_rng(seed), Page(w, h)
    m, pitch = 1.6, 2.35 if small else 2.
    page.line(m, w-m, 2.2, .8, rng)
    page.box(m, 2.9, w-m, 3.1)
    page.line(m, w-m-3, 5.6, 1.7, rng, 1.)
    page.line(m, w-m-9, 7.9, 1.1, rng, 1.)
    count = max(3, round(w/8.5))
    c = (w-2*m+.9)/count
    for i in range(count):
        x = m+i*c
        top = 9
        if i == count-1:
            page.box(x, 9.4, x+c-.9, 19)
            page.ink[round(9.75*SCALE):round(18.65*SCALE), round((x+.35)*SCALE):round((x+c-1.25)*SCALE)] = .12
            page.line(x+.9, x+c-1.6, 12.4, 1.5, rng, 1.)
            page.line(x+.9, x+c-1.6, 15, 1., rng, 1.)
            page.line(x+.9, x+c-1.6, 17.2, .8, rng, 1.)
            top = 19.4
        page.column(x, x+c-.9, top, h-.8, pitch, rng)
        if i:
            page.box(x-.52, 9.2, x-.38, h-1, .8)
    return stock(page.ink, rng)
