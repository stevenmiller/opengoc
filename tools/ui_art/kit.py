# SPDX-License-Identifier: GPL-3.0-or-later
"""A small procedural drawing kit for the interface art: materials, shapes, bevels and pictograms.

Everything is drawn from numbers in this file: seeded hash noise for leather, paper, wood and brass, and
vector shapes (Pillow masks at SUPERSAMPLE times the size, box-filtered down). No picture is read.
The same seed gives the same pixels. Colours are 0..255 RGB tuples.
"""
import math

import numpy as np
from PIL import Image, ImageDraw

import edges

SUPERSAMPLE = 3

# Olive hide, smoked timber, satin brass and dark ink.
LEATHER = (95, 89, 66)
LEATHER_DARK = (37, 34, 28)
WALNUT = (98, 78, 53)
WALNUT_DARK = (46, 38, 30)
BRASS_LIGHT = (237, 218, 159)
BRASS = (179, 153, 95)
BRASS_DARK = (100, 80, 47)
NICKEL = ((247, 245, 232), (167, 163, 148), (69, 66, 60))
PAPER = (246, 239, 207)
PAPER_SHADE = (192, 188, 167)
IVORY = (250, 245, 221)
CARD = (229, 227, 209)
SECTION = (213, 205, 184)
RULE = (115, 99, 78)
INK = (25, 31, 43)
INK_SOFT = (69, 79, 88)
LACQUER = (17, 24, 33)
LACQUER_RED = (185, 24, 31)
NIGHT = (16, 30, 40)
FELT = (28, 70, 50)
DISABLED = (150, 142, 128)


def _hash(ix, iy, seed):
    """A stable integer hash of grid points, 0..1."""
    h = (ix.astype(np.uint64) * np.uint64(374761393) + iy.astype(np.uint64) * np.uint64(668265263)
         + np.uint64((seed * 2246822519 + 3266489917) & 0xFFFFFFFF)) & np.uint64(0xFFFFFFFF)
    h = ((h ^ (h >> np.uint64(13))) * np.uint64(1274126177)) & np.uint64(0xFFFFFFFF)
    h = h ^ (h >> np.uint64(16))
    return (h & np.uint64(0xFFFFFF)).astype(np.float32) / np.float32(0xFFFFFF)


def value_noise(w, h, cx, cy, seed):
    """Smooth value noise with cells of cx by cy pixels, 0..1."""
    xs = np.arange(w, dtype=np.float32) / cx
    ys = np.arange(h, dtype=np.float32) / cy
    x0, y0 = np.floor(xs).astype(np.int64), np.floor(ys).astype(np.int64)
    fx, fy = xs - x0, ys - y0
    sx, sy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    gx = np.arange(x0.max() + 2)
    gy = np.arange(y0.max() + 2)
    grid = _hash(gx[None, :], gy[:, None], seed)
    a = grid[y0][:, x0] * (1 - sx) + grid[y0][:, x0 + 1] * sx
    b = grid[y0 + 1][:, x0] * (1 - sx) + grid[y0 + 1][:, x0 + 1] * sx
    return a * (1 - sy)[:, None] + b * sy[:, None]


def fbm(w, h, cell, seed, octaves=4, stretch=1.0):
    total, amp, norm = np.zeros((h, w), np.float32), 1.0, 0.0
    for o in range(octaves):
        c = max(cell / 2 ** o, 1.0)
        total += amp * value_noise(w, h, c * stretch, c, seed + 101 * o)
        norm += amp
        amp *= 0.5
    return total / norm


def _rgb(c):
    return np.array(c, np.float32) / 255.0


def _mix(a, b, t):
    t = t[..., None]
    return _rgb(a) * (1 - t) + _rgb(b) * t


# Materials: arrays of (h, w, 3) at output resolution, 0..1.

def leather(w, h, seed, base=LEATHER, dark=LEATHER_DARK):
    broad = fbm(w, h, 48, seed, 4)
    pores = value_noise(w, h, 1.7, 1.7, seed + 7)
    crease = fbm(w, h, 14, seed + 3, 3)
    # Smooth tooth rather than thresholded pinholes: high-contrast flecks survive indexing.
    t = np.clip(.62 - .56*(broad-.5) + .055*(pores-.5) + .085*(crease-.5), 0, 1)
    return _mix(base, dark, t * 0.8)


def paper(w, h, seed, base=PAPER, shade=PAPER_SHADE):
    mottle = fbm(w, h, 90, seed, 4)
    fibre = value_noise(w, h, 5, 1.3, seed + 11)
    t = np.clip(.13 + .28*(mottle-.5) + .025*(fibre-.5), 0, 1)
    return _mix(base, shade, t * 0.55)


def stock(w, h, seed, base=PAPER, shade=PAPER_SHADE):
    """Pressed pulp. Fine bent fibres sit proud of the sheet under a shallow top light."""
    sheet = paper(w, h, seed, base, shade)
    rng = np.random.default_rng(seed)
    relief = Image.new('L', (3*w, 3*h), 128)
    draw = ImageDraw.Draw(relief)
    count = w*h//11
    # Most fibres follow the felt. The short ones run across it.
    angle = rng.normal(0, .52, count)
    angle[::3] = rng.uniform(0, math.pi, len(angle[::3]))
    length = rng.uniform(5, 27, count)
    for x, y, dx, dy, bend, tone, width in zip(
            rng.integers(3*w, size=count), rng.integers(3*h, size=count),
            (length*np.cos(angle)).astype(int), (length*np.sin(angle)).astype(int),
            rng.integers(-4, 5, count), rng.integers(47, 220, count), rng.integers(1, 4, count)):
        draw.line((x,y, x+dx//2-bend//2,y+dy//2+bend, x+dx,y+dy), fill=int(tone), width=int(width))
    fibres = (np.asarray(relief.resize((w,h), Image.Resampling.LANCZOS), np.float32)-128)/10
    nap = 3*(value_noise(w,h,2.6,1.3,seed+87)-.5)
    height = fibres + .85*nap
    grain = .79*(height-np.roll(height,1,axis=0)) + .49*fibres + .41*nap
    # A slight ochre cast along the worn outside edges; no speckle on the ink.
    x, y = np.arange(w), np.arange(h)[:,None]
    edge = np.minimum(np.minimum(x,w-1-x), np.minimum(y,h-1-y))
    wear = np.exp(-np.maximum(0,edge+nap)/4.8).astype(np.float32)
    return np.clip(sheet + grain[...,None]/255 - wear[...,None]*_rgb((6,9,13)), 0, 1)


def wood(w, h, seed, base=WALNUT, dark=WALNUT_DARK, vertical=False):
    if vertical:
        return np.transpose(wood(h, w, seed, base, dark), (1, 0, 2))
    warp = fbm(w, h, 160, seed, 3, stretch=3.0)
    y = np.arange(h, dtype=np.float32)[:, None]
    rings = 0.5 + 0.5 * np.sin((y / 9.0 + warp * 14.0) * math.pi)
    pores = value_noise(w, h, 22, 1.0, seed + 9)
    t = .39 + .24*rings**2 + .034*(pores-.5)
    return _mix(base, dark, t)


def brushed(w, h, seed, light=BRASS_LIGHT, mid=BRASS, dark=BRASS_DARK):
    """Brass: a top-to-bottom sheen with brushed streaks."""
    y = np.linspace(0, 1, h, dtype=np.float32)[:, None] * np.ones((1, w), np.float32)
    streak = value_noise(w, h, 40, 1.0, seed)
    t = np.clip(y * 0.9 + (streak - 0.5) * 0.055, 0, 1)
    top = _mix(light, mid, np.clip(t * 2, 0, 1))
    return np.where((t < 0.5)[..., None], top, _mix(mid, dark, np.clip(t * 2 - 1, 0, 1)))


def flat(w, h, colour):
    return np.ones((h, w, 3), np.float32) * _rgb(colour)


def box_blur(a, r):
    """Three box passes (close to a Gaussian) of radius r pixels on a 2-D array; deterministic."""
    r = int(round(r))
    if r < 1:
        return a
    out = a.astype(np.float32)
    for _ in range(3):
        for axis in (0, 1):
            pad = [(0, 0), (0, 0)]
            pad[axis] = (r + 1, r)
            c = np.cumsum(np.pad(out, pad, mode='edge'), axis=axis, dtype=np.float64)
            n = out.shape[axis]
            hi = np.take(c, np.arange(2 * r + 1, 2 * r + 1 + n), axis=axis)
            lo = np.take(c, np.arange(0, n), axis=axis)
            out = ((hi - lo) / (2 * r + 1)).astype(np.float32)
    return out


def shifted(a, dx, dy):
    """The array moved by (dx, dy) pixels, filled with zero (no wrap-around)."""
    out = np.zeros_like(a)
    h, w = a.shape[:2]
    if abs(dx) >= w or abs(dy) >= h:
        return out
    out[max(dy, 0):h + min(dy, 0), max(dx, 0):w + min(dx, 0)] = a[max(-dy, 0):h + min(-dy, 0), max(-dx, 0):w + min(-dx, 0)]
    return out


class Pic:
    """An RGBA picture drawn at SUPERSAMPLE times its size; coordinates are output pixels (floats)."""

    def __init__(self, w, h, background=None, ss=SUPERSAMPLE):
        self.w, self.h, self.ss = w, h, ss
        self.rgb = np.zeros((h * ss, w * ss, 3), np.float32)
        self.a = np.zeros((h * ss, w * ss), np.float32)
        if background is not None:
            self.paint(self.full(), background)

    # masks -----------------------------------------------------------------------------------------------------
    def _mask(self, draw):
        img = Image.new('L', (self.w * self.ss, self.h * self.ss))
        draw(ImageDraw.Draw(img), self.ss)
        return np.asarray(img, np.float32) / 255.0

    def rects(self, boxes):
        """One mask of many axis-aligned boxes (x0, y0, x1, y1)."""
        def d(dr, s):
            for x0, y0, x1, y1 in boxes:
                if x1 <= x0 or y1 <= y0:
                    continue
                dr.rectangle([x0 * s, y0 * s, x1 * s - 1, y1 * s - 1], fill=255)
        return self._mask(d)

    def polys(self, shapes):
        return self._mask(lambda dr, s: [dr.polygon([(x * s, y * s) for x, y in pts], fill=255) for pts in shapes])

    def full(self):
        return np.ones_like(self.a)

    def rect(self, x0, y0, x1, y1, r=0):
        def d(dr, s):
            box = [x0 * s, y0 * s, x1 * s - 1, y1 * s - 1]
            if box[2] < box[0] or box[3] < box[1]:
                return
            if r > 0:
                dr.rounded_rectangle(box, radius=r * s, fill=255)
            else:
                dr.rectangle(box, fill=255)
        return self._mask(d)

    def ellipse(self, x0, y0, x1, y1):
        if x1 <= x0 or y1 <= y0:
            return np.zeros_like(self.a)
        return self._mask(lambda dr, s: dr.ellipse([x0 * s, y0 * s, x1 * s - 1, y1 * s - 1], fill=255))

    def circle(self, cx, cy, r):
        return self.ellipse(cx - r, cy - r, cx + r, cy + r)

    def poly(self, pts):
        return self._mask(lambda dr, s: dr.polygon([(x * s, y * s) for x, y in pts], fill=255))

    def line(self, pts, width):
        def d(dr, s):
            dr.line([(x * s, y * s) for x, y in pts], fill=255, width=max(1, round(width * s)), joint='curve')
            for x, y in (pts[0], pts[-1]):
                rr = width * s / 2
                dr.ellipse([x * s - rr, y * s - rr, x * s + rr, y * s + rr], fill=255)
        return self._mask(d)

    def stroke(self, pts, width):
        """An even-width stroke along a path: round discs stamped densely along every segment."""
        def d(dr, s):
            rr = width * s / 2
            for (xa, ya), (xb, yb) in zip(pts, pts[1:] or pts):
                n = max(1, int(math.hypot(xb - xa, yb - ya) * s / max(rr / 3, 0.5)))
                for k in range(n + 1):
                    x, y = (xa + (xb - xa) * k / n) * s, (ya + (yb - ya) * k / n) * s
                    dr.ellipse([x - rr, y - rr, x + rr, y + rr], fill=255)
        return self._mask(d)

    def arc(self, x0, y0, x1, y1, start, end, width):
        return self._mask(lambda dr, s: dr.arc([x0 * s, y0 * s, x1 * s - 1, y1 * s - 1], start, end, fill=255,
                                               width=max(1, round(width * s))))

    def ring(self, cx, cy, r_out, r_in):
        return np.clip(self.circle(cx, cy, r_out) - self.circle(cx, cy, r_in), 0, 1)

    def shrink(self, mask, px):
        """The mask eroded by about px output pixels (a blur threshold)."""
        b = box_blur(mask, px * self.ss / 2)
        return np.clip((b - 0.5) * 4 + 0.5, 0, 1) * mask if px > 0 else mask

    # painting --------------------------------------------------------------------------------------------------
    def material(self, arr):
        """Upsamples an output-resolution material to the drawing size."""
        return np.repeat(np.repeat(arr, self.ss, axis=0), self.ss, axis=1)

    def paint(self, mask, src, alpha=1.0):
        if isinstance(src, tuple):
            src = _rgb(src)[None, None, :]
        elif src.shape[0] != self.rgb.shape[0]:
            src = self.material(src)
        m = (mask * alpha)[..., None]
        self.rgb = self.rgb * (1 - m) + src * m
        self.a = self.a + (1 - self.a) * mask * alpha

    def tone(self, mask, amount):
        """Lightens (amount > 0) or darkens (< 0) the picture under the mask."""
        m = (mask * amount)[..., None]
        self.rgb = np.where(m > 0, self.rgb + (1 - self.rgb) * m, self.rgb * (1 + m))

    def bevel(self, mask, width, strength=0.45, inside=None):
        """Lights the top-left edges of a shape and shades its bottom-right ones."""
        b = box_blur(mask, width * self.ss / 2)
        k = max(1, int(width * self.ss / 2))
        g = np.zeros_like(b)
        g[k:, k:] = b[:-k, :-k] - b[k:, k:]
        g[:k, :] = 0
        g[:, :k] = 0
        region = mask if inside is None else inside
        self.tone(np.clip(g * 2.5, -1, 1) * region * strength, 1.0)

    def shadow(self, mask, dx, dy, blur, strength=0.55):
        s = shifted(mask, round(dx * self.ss), round(dy * self.ss))
        s = box_blur(s, blur * self.ss / 2)
        self.rgb = self.rgb * (1 - (s * strength)[..., None])
        self.a = self.a + (1 - self.a) * s * strength

    def image(self, threshold=None):
        """Box-filtered to the output size. With a threshold, alpha becomes 0 or 255 (sprite keys), and a soft edge
        is mixed with the colour the sprite lies on, where that is known (edges.py)."""
        s, h, w = self.ss, self.h, self.w
        a = self.a.reshape(h, s, w, s).mean(axis=(1, 3))
        rgb = (self.rgb * self.a[..., None]).reshape(h, s, w, s, 3).mean(axis=(1, 3))
        rgb = rgb / np.maximum(a, 1e-6)[..., None]
        if threshold is not None and edges._ground is None:
            a = (a >= threshold).astype(np.float32)
        out = np.dstack([np.clip(rgb, 0, 1) * 255, np.clip(a, 0, 1) * 255])
        image = Image.fromarray(np.round(out).astype(np.uint8), 'RGBA')
        return image if threshold is None or edges._ground is None else edges.key(image)


# Pictograms --------------------------------------------------------------------------------------------------------
# Each draws into the box (x, y, size) on a 100-unit grid with one ink and one accent.

class Glyph:
    def __init__(self, pic, x, y, size):
        self.p, self.x, self.y, self.k = pic, x, y, size / 100.0

    def t(self, u, v):
        return self.x + u * self.k, self.y + v * self.k

    def rect(self, u0, v0, u1, v1, r=0):
        (x0, y0), (x1, y1) = self.t(u0, v0), self.t(u1, v1)
        return self.p.rect(x0, y0, x1, y1, r * self.k)

    def ellipse(self, u0, v0, u1, v1):
        (x0, y0), (x1, y1) = self.t(u0, v0), self.t(u1, v1)
        return self.p.ellipse(x0, y0, x1, y1)

    def poly(self, pts):
        return self.p.poly([self.t(u, v) for u, v in pts])

    def line(self, pts, width):
        return self.p.line([self.t(u, v) for u, v in pts], width * self.k)

    def stroke(self, pts, width):
        return self.p.stroke([self.t(u, v) for u, v in pts], width * self.k)

    def ring(self, cx, cy, r_out, r_in):
        x, y = self.t(cx, cy)
        return self.p.ring(x, y, r_out * self.k, r_in * self.k)

    def arc(self, u0, v0, u1, v1, a0, a1, width):
        (x0, y0), (x1, y1) = self.t(u0, v0), self.t(u1, v1)
        return self.p.arc(x0, y0, x1, y1, a0, a1, width * self.k)


def _fedora_man(g, cx, top, scale, ink, band, face):
    """A man in a fedora: the crown covers the top of the head and the brim sits at the brow."""
    p = g.p
    s = scale
    p.paint(g.poly([(cx - 26 * s, 100), (cx - 22 * s, top + 52 * s), (cx - 8 * s, top + 44 * s), (cx + 8 * s, top + 44 * s),
                    (cx + 22 * s, top + 52 * s), (cx + 26 * s, 100)]), ink)
    p.paint(g.poly([(cx - 5 * s, top + 44 * s), (cx + 5 * s, top + 44 * s), (cx, top + 60 * s)]), band)   # shirt
    p.paint(g.poly([(cx - 1.5 * s, top + 47 * s), (cx + 1.5 * s, top + 47 * s), (cx + 2.5 * s, top + 60 * s), (cx - 2.5 * s, top + 60 * s)]), ink)
    p.paint(g.ellipse(cx - 10 * s, top + 14 * s, cx + 10 * s, top + 46 * s), face)                      # head
    p.paint(g.rect(cx - 12 * s, top + 6 * s, cx + 12 * s, top + 25 * s, 6 * s), ink)                     # crown
    p.paint(g.ellipse(cx - 20 * s, top + 21 * s, cx + 20 * s, top + 28 * s), ink)                       # brim
    p.paint(g.rect(cx - 12 * s, top + 18 * s, cx + 12 * s, top + 22 * s), band)                          # hat band
    p.paint(g.stroke([(cx - 4 * s, top + 8 * s), (cx, top + 12 * s), (cx + 4 * s, top + 8 * s)], 1.6 * s), face)   # crease


def _mix_colour(a, b, t):
    return tuple(round(x * (1 - t) + y * t) for x, y in zip(a, b))


def pictogram(pic, name, x, y, size, ink=INK, accent=LACQUER_RED, paper=CARD):
    g = Glyph(pic, x, y, size)
    p = pic
    if name == 'trio':
        back = INK_SOFT if ink == INK else ink
        _fedora_man(g, 24, 22, 0.8, back, paper, _mix_colour(back, paper, 0.35))
        _fedora_man(g, 76, 22, 0.8, back, paper, _mix_colour(back, paper, 0.35))
        _fedora_man(g, 50, 8, 1.0, ink, accent, _mix_colour(ink, paper, 0.3))
    elif name == 'ledger':
        p.paint(g.poly([(6, 30), (48, 24), (50, 86), (8, 92)]), paper)
        p.paint(g.poly([(52, 24), (94, 30), (92, 92), (50, 86)]), paper)
        for side in (g.line([(6, 30), (48, 24), (50, 86), (8, 92), (6, 30)], 3), g.line([(52, 24), (94, 30), (92, 92), (50, 86), (52, 24)], 3)):
            p.paint(side, ink)
        for k in range(5):
            p.paint(g.line([(13, 40 + 10 * k), (43, 36 + 10 * k)], 2.2), ink)
            p.paint(g.line([(58, 36 + 10 * k), (86, 40 + 10 * k)], 2.2), ink)
        p.paint(g.line([(73, 34), (73, 88)], 1.6), accent)
        for k in range(4):
            p.paint(g.ellipse(64, 66 - 9 * k, 98, 78 - 9 * k), accent if k == 3 else ink)
            p.paint(g.ellipse(67, 67 - 9 * k, 95, 75 - 9 * k), paper)
        p.paint(g.ellipse(70, 42, 92, 50), accent)
    elif name == 'scales':
        p.paint(g.rect(47, 14, 53, 86), ink)
        p.paint(g.poly([(26, 92), (74, 92), (66, 84), (34, 84)]), ink)
        p.paint(g.line([(12, 24), (88, 24)], 5), ink)
        p.paint(g.ellipse(43, 6, 57, 20), accent)
        for cx in (18, 82):
            p.paint(g.line([(cx, 24), (cx - 12, 58)], 2), ink)
            p.paint(g.line([(cx, 24), (cx + 12, 58)], 2), ink)
            p.paint(g.poly([(cx - 16, 58), (cx + 16, 58), (cx + 10, 68), (cx - 10, 68)]), accent)
    elif name == 'dove':
        # A dove rising, carrying a sprig, opposite a red dagger.
        wing = [(34, 53), (18, 40), (3, 7), (24, 22), (14, 4), (43, 24), (49, 39),
                (55, 34), (65, 34), (74, 43), (65, 45), (60, 59), (49, 70),
                (31, 73), (18, 93), (2, 76), (23, 65)]
        p.paint(g.poly(wing), ink)
        p.paint(g.poly([(28, 63), (48, 46), (56, 39), (63, 38), (60, 48), (48, 64), (34, 68)]), IVORY)
        p.paint(g.poly([(23, 23), (39, 33), (46, 49)]), IVORY)
        p.paint(g.ellipse(56, 39, 61, 44), ink)
        p.paint(g.stroke([(67, 35), (70, 52), (65, 73)], 3), (53, 87, 39))
        p.paint(g.poly([(69, 62), (56, 53), (67, 54), (78, 47), (76, 57)]), (53, 87, 39))
        p.paint(g.rect(84, 6, 94, 37, 3), ink)
        p.paint(g.poly([(80, 36), (98, 36), (97, 72), (89, 97), (81, 72)]), accent)
        p.paint(g.poly([(89, 38), (95, 38), (89, 82)]), paper)
        p.paint(g.rect(75, 29, 100, 37), ink)
    elif name == 'telephone':
        # a desk telephone of the 1930s: oval base, a domed body with a round dial on its front, a cradle on top
        # and the handset lying across it; thin paper lines keep the black parts apart
        p.paint(g.ellipse(6, 80, 94, 98), ink)
        p.paint(g.poly([(16, 88), (24, 50), (36, 42), (64, 42), (76, 50), (84, 88)]), ink)
        p.paint(g.stroke([(10, 88), (90, 88)], 1.6), paper)
        p.paint(g.rect(30, 30, 37, 44), ink)                                   # cradle forks
        p.paint(g.rect(63, 30, 70, 44), ink)
        handset = [(8, 30), (16, 14), (84, 14), (92, 30), (84, 32), (76, 24), (24, 24), (16, 32)]
        p.paint(g.poly(handset), ink)
        p.paint(g.ellipse(4, 26, 22, 36), ink)                                 # ear and mouth cups
        p.paint(g.ellipse(78, 26, 96, 36), ink)
        p.paint(g.ellipse(29, 50, 71, 92), paper)                              # dial plate rim
        p.paint(g.ellipse(32, 53, 68, 89), ink)
        for k in range(10):
            a = math.radians(-50 - 28 * k)
            u, v = 50 + 12.5 * math.cos(a), 71 - 12.5 * math.sin(a)
            p.paint(g.ellipse(u - 3.6, v - 3.6, u + 3.6, v + 3.6), paper)      # finger holes
        p.paint(g.ellipse(44, 65, 56, 77), accent)                             # centre card
        p.paint(g.stroke([(61, 81), (66, 86)], 2.2), paper)                    # finger stop
    elif name == 'gazette':
        p.paint(g.poly([(10, 14), (82, 10), (90, 88), (16, 92)]), paper)
        p.paint(g.line([(10, 14), (82, 10), (90, 88), (16, 92), (10, 14)], 3), ink)
        p.paint(g.poly([(18, 20), (78, 17), (79, 29), (19, 32)]), ink)
        p.paint(g.poly([(20, 38), (46, 37), (47, 60), (21, 61)]), accent)
        for k in range(6):
            p.paint(g.line([(52, 38 + 6 * k), (79, 36 + 6 * k)], 2), ink)
        for k in range(3):
            p.paint(g.line([(22, 68 + 7 * k), (82, 65 + 7 * k)], 2), ink)
    elif name == 'chart':
        p.paint(g.line([(10, 8), (10, 90), (94, 90)], 4), ink)
        for k, hgt in enumerate((22, 34, 30, 52)):
            u = 20 + 19 * k
            p.paint(g.rect(u, 88 - hgt, u + 12, 88), ink)
        p.paint(g.line([(16, 60), (38, 44), (56, 52), (86, 18)], 4), accent)
        p.paint(g.poly([(76, 14), (92, 10), (89, 27)]), accent)
    elif name == 'plan':
        p.paint(g.rect(8, 10, 92, 92, 3), paper)
        for k in range(4):
            p.paint(g.line([(8 + 21 * k + 10, 10), (8 + 21 * k + 10, 92)], 3), ink)
            p.paint(g.line([(8, 10 + 20 * k + 10), (92, 10 + 20 * k + 10)], 3), ink)
        p.paint(g.line([(8, 88), (88, 12)], 5), ink)
        p.paint(g.line([(8, 10), (92, 10), (92, 92), (8, 92), (8, 10)], 3), ink)
        p.paint(g.poly([(52, 58), (70, 58), (61, 82)]), accent)
        p.paint(g.ellipse(50, 38, 72, 60), accent)
        p.paint(g.ellipse(57, 45, 65, 53), paper)
    elif name == 'files':
        for j in range(3):
            p.paint(g.rect(12+25*j, 8+14*j, 35+25*j, 21+14*j), accent)
            p.paint(g.rect(8, 18+14*j, 92, 25+14*j), ink)
        p.paint(g.rect(4, 57, 96, 94), ink)
        p.paint(g.rect(30, 67, 70, 82), paper)
    elif name == 'dial':
        # a safe dial
        p.paint(g.ellipse(8, 8, 92, 92), ink)
        p.paint(g.ellipse(16, 16, 84, 84), paper)
        for k in range(24):
            a = 2 * math.pi * k / 24
            r0 = 30 if k % 3 else 25
            p.paint(g.line([(50 + r0 * math.cos(a), 50 + r0 * math.sin(a)), (50 + 33 * math.cos(a), 50 + 33 * math.sin(a))], 2.2), ink)
        p.paint(g.ellipse(32, 32, 68, 68), ink)
        p.paint(g.ellipse(38, 38, 62, 62), accent)
        p.paint(g.line([(50, 50), (50, 30)], 6), ink)
    elif name == 'query':
        # one even stroke: a hook round the top, a short curve back to the middle, a straight stem; a separate dot
        path = []
        for k in range(0, 49):
            a = math.radians(200 - 5 * k)     # from the left, over the top, round to the lower right
            path.append((50 + 20 * math.cos(a), 32 - 20 * math.sin(a)))
        x0, y0 = path[-1]
        for k in range(1, 17):                # a smooth curve back to the middle (quadratic, control below)
            t = k / 16
            path.append(((1 - t) ** 2 * x0 + 2 * t * (1 - t) * 50 + t * t * 50, (1 - t) ** 2 * y0 + 2 * t * (1 - t) * 52 + t * t * 62))
        path.append((50, 68))
        p.paint(g.stroke(path, 11), ink)
        p.paint(g.ellipse(43.5, 80, 56.5, 93), accent)
    elif name == 'tower':
        # a stepped tower block with a spire
        p.paint(g.rect(18, 46, 82, 100), ink)
        p.paint(g.rect(28, 28, 72, 48), ink)
        p.paint(g.rect(37, 12, 63, 30), ink)
        p.paint(g.poly([(46, 12), (54, 12), (50, -6)]), ink)
        for row in range(5):
            for col in range(5):
                p.paint(g.rect(24 + col * 11.5, 52 + row * 9, 30 + col * 11.5, 58 + row * 9), accent if (row + col) % 3 == 0 else paper)
        for col in range(3):
            p.paint(g.rect(33 + col * 12, 33, 39 + col * 12, 42), paper)
        p.paint(g.rect(43, 17, 57, 25), accent)
    elif name == 'male':
        # the ring, and an arrow that starts outside it and points out at 45 degrees
        cx, cy, r = 40, 60, 17
        p.paint(g.ellipse(cx - r - 4, cy - r - 4, cx + r + 4, cy + r + 4), ink)
        p.paint(g.ellipse(cx - r + 4, cy - r + 4, cx + r - 4, cy + r - 4), paper)
        d = math.sqrt(0.5)
        start = (cx + (r + 10) * d, cy - (r + 10) * d)
        tip = (82, 18)
        base = (tip[0] - 15 * d, tip[1] + 15 * d)
        p.paint(g.stroke([start, base], 7), ink)
        p.paint(g.poly([tip, (base[0] - 8.5 * d, base[1] - 8.5 * d), (base[0] + 8.5 * d, base[1] + 8.5 * d)]), ink)
    elif name == 'female':
        cx, cy, r = 50, 36, 18
        p.paint(g.ellipse(cx - r - 4, cy - r - 4, cx + r + 4, cy + r + 4), ink)
        p.paint(g.ellipse(cx - r + 4, cy - r + 4, cx + r - 4, cy + r - 4), paper)
        p.paint(g.stroke([(50, 57), (50, 80)], 7), ink)
        p.paint(g.stroke([(38, 70), (62, 70)], 7), ink)
    elif name == 'left':
        p.paint(g.poly([(70, 12), (70, 88), (22, 50)]), accent)
    elif name == 'right':
        p.paint(g.poly([(30, 12), (30, 88), (78, 50)]), accent)
    elif name == 'check':
        p.paint(g.line([(14, 54), (40, 82), (88, 16)], 13), ink)
    elif name == 'cross':
        p.paint(g.line([(16, 16), (84, 84)], 14), ink)
        p.paint(g.line([(84, 16), (16, 84)], 14), ink)
    elif name == 'fedora':
        # a hat lying on its brim, seen from the side: a low pinched crown and a brim turned up at the back
        p.paint(g.poly([(2, 74), (10, 68), (30, 66), (70, 66), (92, 64), (99, 58), (98, 70), (88, 78), (50, 82), (10, 80)]), ink)
        p.paint(g.poly([(24, 70), (28, 46), (36, 38), (46, 42), (54, 38), (64, 38), (72, 46), (76, 70)]), ink)
        p.paint(g.poly([(25, 62), (75, 62), (76, 70), (24, 70)]), accent)
        p.paint(g.line([(36, 40), (46, 50), (56, 41)], 2.5), paper)
    elif name in ('bust', 'bust_hat'):
        p.paint(g.poly([(4, 100), (10, 76), (32, 66), (68, 66), (90, 76), (96, 100)]), ink)
        p.paint(g.ellipse(30, 18, 70, 70), INK_SOFT)
        if name == 'bust_hat':
            p.paint(g.rect(29, 8, 71, 38, 10), ink)
            p.paint(g.ellipse(13, 32, 87, 44), ink)
            p.paint(g.rect(29, 28, 71, 34), accent)
    else:
        raise ValueError(f'unknown pictogram {name}')


# Kit pieces ---------------------------------------------------------------------------------------------------------

def brass_frame(pic, x0, y0, x1, y1, width, seed, r=0):
    """A bevelled brass rim around a rectangle (the rim lies inside the box)."""
    outer = pic.rect(x0, y0, x1, y1, r)
    inner = pic.rect(x0 + width, y0 + width, x1 - width, y1 - width, max(r - width, 0))
    rim = np.clip(outer - inner, 0, 1)
    pic.paint(rim, brushed(pic.w, pic.h, seed))
    pic.bevel(outer, max(1, width * 0.6), 0.6, inside=rim)
    pic.bevel(1 - inner, max(1, width * 0.5), 0.4, inside=rim)
    return inner


def deco_corners(pic, x0, y0, x1, y1, size, colour, width):
    """Stepped Art Deco corner marks inside a box."""
    paths = []
    for sx, sy, cx, cy in ((1, 1, x0, y0), (-1, 1, x1, y0), (1, -1, x0, y1), (-1, -1, x1, y1)):
        for k in range(3):
            d = size * (1 - k * 0.3)
            paths.append([(cx + sx * k * width * 2, cy + sy * d), (cx + sx * k * width * 2, cy + sy * k * width * 2),
                          (cx + sx * d, cy + sy * k * width * 2)])

    def draw(dr, s):
        for pts in paths:
            dr.line([(x * s, y * s) for x, y in pts], fill=255, width=max(1, round(width * s)), joint='curve')
    pic.paint(pic._mask(draw), colour)


def plate(pic, x0, y0, x1, y1, seed, face=IVORY, rim=True, state='normal'):
    """A button face: an ivory plate with a fine brass rule; pressed is sunk and darker, disabled greyed."""
    w, h = pic.w, pic.h
    if state == 'disabled':
        face = DISABLED
    body = pic.rect(x0, y0, x1, y1, 1)
    pic.paint(body, paper(w, h, seed, face, tuple(int(c * 0.86) for c in face)))
    if state == 'pressed':
        pic.tone(body, -0.18)
        pic.bevel(1 - body, max(1, (y1 - y0) / 10), 0.5, inside=body)
    else:
        pic.bevel(body, max(1, (y1 - y0) / 10), 0.5)
    if rim and (y1 - y0) >= 12:
        inset = max(2, (y1 - y0) / 7)
        line = np.clip(pic.rect(x0 + inset, y0 + inset, x1 - inset, y1 - inset) -
                       pic.rect(x0 + inset + 1, y0 + inset + 1, x1 - inset - 1, y1 - inset - 1), 0, 1)
        pic.paint(line, BRASS_DARK if state != 'disabled' else (120, 112, 100), 0.8)
    return body


def tab(pic, x0, y0, x1, y1, icon, seed, pressed=False):
    """An index tab: a leather tab with a brass rim and an ivory card showing a pictogram."""
    w, h = x1 - x0, y1 - y0
    r = h * 0.22
    body = pic.rect(x0, y0, x1, y1 + r, r)
    body *= pic.rect(x0, y0, x1, y1)
    pic.paint(body, leather(pic.w, pic.h, seed, (70, 30, 26) if pressed else LEATHER, (34, 14, 12) if pressed else LEATHER_DARK))
    rim_w = max(2, h * 0.07)
    inner = brass_frame(pic, x0 + 1, y0 + 1, x1 - 1, y1 + r, rim_w, seed + 1, r)
    inner *= pic.rect(x0, y0, x1, y1)
    card = pic.rect(x0 + rim_w + 2, y0 + rim_w + 2, x1 - rim_w - 2, y1 - 2, r * 0.6)
    pic.paint(card, paper(pic.w, pic.h, seed + 2, IVORY if pressed else CARD, PAPER_SHADE))
    if not pressed:
        pic.tone(card, -0.12)
    pic.bevel(card, max(1, h * 0.04), 0.35)
    side = h - 2 * rim_w - 8
    pictogram(pic, icon, x0 + (w - side) / 2, y0 + rim_w + 4, side, INK, LACQUER_RED if pressed else (128, 60, 44),
              IVORY if pressed else CARD)
    if pressed:
        glow = np.clip(card - pic.shrink(card, max(2, h * 0.06)), 0, 1)
        pic.paint(glow, LACQUER_RED, 0.85)
    return body


def scrollbar(pic, x0, y0, x1, y1, seed, pos=0.3):
    """A vertical scrollbar: a sunk walnut track, two brass arrow caps and an ivory thumb."""
    w = x1 - x0
    track = pic.rect(x0, y0, x1, y1, w / 3)
    pic.paint(track, wood(pic.w, pic.h, seed, WALNUT, WALNUT_DARK, vertical=True))
    pic.bevel(1 - track, w / 6, 0.5, inside=track)
    for top in (True, False):
        cy0 = y0 if top else y1 - w
        cap = pic.rect(x0, cy0, x1, cy0 + w, w / 4)
        pic.paint(cap, brushed(pic.w, pic.h, seed + 3))
        pic.bevel(cap, w / 8, 0.5)
        m = w * 0.28
        tri = [(x0 + m, cy0 + w - m), (x1 - m, cy0 + w - m), (x0 + w / 2, cy0 + m)] if top else \
              [(x0 + m, cy0 + m), (x1 - m, cy0 + m), (x0 + w / 2, cy0 + w - m)]
        pic.paint(pic.poly(tri), INK)
    span = (y1 - y0) - 3 * w
    ty = y0 + w + span * pos
    plate(pic, x0 + 1, ty, x1 - 1, ty + w * 1.2, seed + 5)


def card(pic, x0, y0, x1, y1, seed, rules=True):
    """An index card: ivory stock, a red top rule and faint blue lines, with a soft shadow."""
    body = pic.rect(x0, y0, x1, y1, 2)
    pic.shadow(body, 2, 3, 3, 0.45)
    pic.paint(body, paper(pic.w, pic.h, seed, IVORY, PAPER_SHADE))
    if rules:
        h = y1 - y0
        pic.paint(pic.rect(x0 + 4, y0 + h * 0.18, x1 - 4, y0 + h * 0.18 + 1.2), LACQUER_RED, 0.8)
        y = y0 + h * 0.18 + 10
        while y < y1 - 6:
            pic.paint(pic.rect(x0 + 4, y, x1 - 4, y + 1), (120, 140, 170), 0.45)
            y += 10
    return body


def clipboard(pic, x0, y0, x1, y1, seed):
    """A walnut clipboard with a sheet of paper and a brass clip."""
    board = pic.rect(x0, y0, x1, y1, 6)
    pic.shadow(board, 3, 4, 5, 0.5)
    pic.paint(board, wood(pic.w, pic.h, seed, vertical=True))
    pic.bevel(board, 3, 0.5)
    w = x1 - x0
    card(pic, x0 + 8, y0 + 22, x1 - 8, y1 - 8, seed + 1)
    clip = pic.rect(x0 + w * 0.3, y0 + 6, x1 - w * 0.3, y0 + 30, 5)
    pic.shadow(clip, 1, 2, 2, 0.5)
    pic.paint(clip, brushed(pic.w, pic.h, seed + 2))
    pic.bevel(clip, 2, 0.6)
    pic.paint(pic.ring(x0 + w / 2, y0 + 12, 5, 2.5), BRASS_DARK)


def panel(pic, x0, y0, x1, y1, seed):
    """A leather panel with a brass rim and gold-tooled deco corners."""
    body = pic.rect(x0, y0, x1, y1, 4)
    pic.shadow(body, 3, 4, 6, 0.5)
    pic.paint(body, leather(pic.w, pic.h, seed))
    inner = brass_frame(pic, x0, y0, x1, y1, 4, seed + 1, 4)
    pic.bevel(1 - inner, 3, 0.4, inside=inner)
    deco_corners(pic, x0 + 10, y0 + 10, x1 - 10, y1 - 10, 22, BRASS, 1.6)
    return inner
