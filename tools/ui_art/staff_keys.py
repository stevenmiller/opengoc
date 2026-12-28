# SPDX-License-Identifier: GPL-3.0-or-later
"""The staff keys of the personnel page and the building window: field, rim and money sign.

Every key has its own coloured, mottled field inside a soft rim with cut corners. A pressed key
has a red line between two dark ones, over the same picture. The money sign is drawn here too:
a round gold tube bent along dollar.py's S, lit from the upper right, with a dark outline and a
soft shadow. All of it is plain arithmetic on the printed grid, so it needs no studio sitting.
"""
from functools import lru_cache
from random import Random

import numpy as np
from PIL import Image, ImageChops, ImageFilter

import dollar

UNIT = 12                           # samples across one printed pixel
# Outer and inner line of the rim, each as (upper right, lower left).
REST = {'large': (('#a98f7a', '#b7a58e'), ('#cfc8a2', '#ebe5c8')),
        'small': (('#cfbf9e', '#f7efda'), ('#a99a82', '#e2dabb')),
        'shop': (('#f7efda', '#f7efda'), ('#bdb196', '#ddd3b2'))}
DOWN = {'large': ('#651a1e', '#f2140c', '#701c22'), 'small': ('#561214', '#f2140c'), 'shop': ('#561214', '#f2140c')}
GLINT = '#f98a12'
BLANK = ('#f6f1e2', '#e9e2cb')
# Fields: the light in the middle, the tone round it, the tone at the edge, and how strongly it is mottled.
FIELDS = {
    'pay': {'large': ('#e2bda6', '#d0a07c', '#b47a50', 6), 'small': ('#d8cfb8', '#deb8a4', '#cf9e76', 5)},
    'boot': {'large': ('#d3c4a6', '#cfbf9f', '#c6b494', 3), 'small': ('#d8d0ae', '#d5cca8', '#cbbf9c', 2)},
}
# Fields that change from top to bottom, as (height, tone).
SCENES = {
    'crew': ((0, '#a08d80'), (.28, '#a3a08c'), (.42, '#8f9f68'), (.62, '#7d8a50'), (1, '#8a7c5c')),
    'ladder': ((0, '#bda99e'), (.38, '#aeab95'), (.58, '#b0a88c'), (.76, '#ba9b7a'), (1, '#938c7d')),
}


def rgb(tone):
    return np.array([int(tone[i:i+2], 16) for i in (1, 3, 5)], float)


def ramp(at, stops):
    """Mix a list of (place, tone) at every value of `at`."""
    places = [p for p, _ in stops]
    tones = np.array([rgb(t) for _, t in stops])
    return np.stack([np.interp(at, places, tones[:, c]) for c in range(3)], -1)


# --- the sign --------------------------------------------------------------

# Radii of the S and its half stroke, the bar's reach and half width, the outline: all in printed pixels.
SIGN = {'large': dict(rx=6.0, ry=8.0, half=1.5, reach=1.44, bar=1.0, line=1.1, shade=2),
        'small': dict(rx=4.2, ry=5.9, half=1.1, reach=1.52, bar=1.0, line=1.0, shade=1)}
GOLD = ((0, '#7a4a22'), (.30, '#a8683a'), (.58, '#d0885a'), (.70, '#dfa636'), (.80, '#f8d838'), (1, '#ffe84c'))
OUTLINE = '#28240c'
SHADE = {'large': '#5a402a', 'small': '#4c4a3a'}


def _nearest(x, y, points):
    """Distance from every sample to a polyline, the way there, and how far along it is."""
    best = np.full(x.shape, 1e9)
    ux, uy, along = np.zeros(x.shape), np.zeros(x.shape), np.zeros(x.shape)
    n = len(points)-1
    for i, ((ax, ay), (bx, by)) in enumerate(zip(points, points[1:])):
        dx, dy = bx-ax, by-ay
        long = dx*dx+dy*dy
        if not long:
            continue
        t = np.clip(((x-ax)*dx+(y-ay)*dy)/long, 0, 1)
        vx, vy = x-ax-t*dx, y-ay-t*dy
        d = np.hypot(vx, vy)
        near = d < best
        best = np.where(near, d, best)
        ux, uy, along = np.where(near, vx, ux), np.where(near, vy, uy), np.where(near, (i+t)/n, along)
    return best, ux, uy, along


@lru_cache(maxsize=None)
def sign(cut, size, centre):
    """The gold sign and its shadow, `size` printed pixels large, as two RGBA layers."""
    k = SIGN[cut]
    w, h = size
    ys, xs = np.mgrid[0:h*UNIT, 0:w*UNIT]
    x, y = (xs+.5)/UNIT-centre[0], (ys+.5)/UNIT-centre[1]
    path = dollar.bowls(0, 0, k['rx'], -k['ry'], 6)
    d, ux, uy, along = _nearest(x, y, path)
    end = np.clip((np.abs(along-.5)-.40)/.10, 0, 1)         # the strokes thicken to their ends, like a serif
    half = k['half']*(1+.22*end)
    lamp = np.array((.42, -.62, .66))
    lamp /= np.linalg.norm(lamp)
    body = d < half
    nx, ny = (np.where(body, v/half, 0)*.97 for v in (ux, uy))
    tone = np.clip(nx*lamp[0]+ny*lamp[1]+np.sqrt(np.clip(1-nx*nx-ny*ny, 0, 1))*lamp[2], 0, 1)
    # The bar passes behind the S and shows in the hollows and at its ends: dull on the left, bright on the right.
    top = k['ry']*k['reach']
    bar = np.maximum(np.abs(x)-k['bar'], np.abs(y)-top)
    solid = body | (bar < 0)
    tone = np.where(body, tone, np.where(x < 0, .48, .90))
    # The hollows lie in deep shade right beside the bar, so no chink of the field shows between it and the S.
    hollow = (np.abs(x) < k['bar']+k['shade']) & (np.abs(y) < k['ry'])
    edge = solid | (d-half < k['line']) | (bar < 1) | hollow

    # One clean tone to a printed pixel: gold, outline or nothing, whichever fills most of it.
    def share(a):
        return a.astype(float).reshape(h, UNIT, w, UNIT).mean((1, 3))

    gilt, dark = share(solid), share(edge)
    face = ramp(share(np.where(solid, tone, 0))/np.maximum(gilt, 1e-6), GOLD)
    face = np.where((gilt >= .5)[..., None], face, rgb(OUTLINE))
    mark = Image.fromarray(face.astype('uint8'), 'RGB').convert('RGBA')
    mark.putalpha(Image.fromarray(np.where(dark >= .5, 255, 0).astype('uint8')))
    fall = mark.getchannel('A').resize((w*4, h*4), Image.Resampling.NEAREST)
    fall = ImageChops.offset(fall, 4, 4).filter(ImageFilter.GaussianBlur(4.5)).resize(size, Image.Resampling.BOX)
    shade = Image.new('RGBA', size, SHADE[cut])
    shade.putalpha(fall.point(lambda v: v*165//255))
    return mark, shade


# --- field and rim ---------------------------------------------------------

def field(name, cut, size):
    """The coloured ground behind a subject, or None where the subject brings its own."""
    w, h = size
    cut = 'small' if cut == 'shop' else cut
    grain = np.random.default_rng(1927)
    ys, xs = np.mgrid[0:h, 0:w]
    if name in SCENES:
        page = ramp((ys+.5)/h, SCENES[name])
        mottle = 5
    else:
        inner, ring, edge, mottle = FIELDS.get(name, FIELDS['boot'])[cut]
        reach = np.hypot((xs+.5-w/2)/(w/2), (ys+.5-h/2)/(h/2))
        page = ramp(reach, ((.25, inner), (.75, ring), (1.22, edge)))
    # Warm and pale spots a pixel or two wide, not an even screen.
    spots = Image.fromarray(grain.integers(0, 256, (h, w), 'uint8')).filter(ImageFilter.GaussianBlur(.6))
    spots = np.asarray(spots, float)
    spots = (spots-spots.mean())/max(spots.std(), 1)
    page += (spots*mottle*.55)[..., None]*np.array((.8, 1, 1.15))
    return Image.fromarray(np.clip(page, 0, 255).astype('uint8'), 'RGB')


def depth(size, cut):
    """How many lines each pixel lies inside the key's outline; below zero is outside it."""
    w, h = size
    ys, xs = np.mgrid[0:h, 0:w]
    dx, dy = np.minimum(xs, w-1-xs), np.minimum(ys, h-1-ys)
    flat, corner = np.minimum(dx, dy), dx+dy
    if cut == 'large':
        slope = np.where(corner < 3, -1, np.where(corner < 5, 0, corner-4))
    elif cut == 'small':
        slope = corner-2
    else:
        slope = corner-1
    return np.minimum(flat, slope)


def rim(page, cut, state):
    """Draw the lines round a page of the key's full size, and return it with the key's outline and where the lines are."""
    w, h = page.size
    row = depth(page.size, cut)
    count = len(DOWN[cut] if state == 1 else REST[cut])
    art = np.asarray(page.convert('RGB'), float).copy()
    ys, xs = np.mgrid[0:h, 0:w]
    upper = (xs/w-ys/h) > 0
    if state == 1:
        for i, tone in enumerate(DOWN[cut]):
            art[row == i] = rgb(tone)
        if cut == 'large':
            art[(row == 1) & (xs/w-ys/h > .70)] = rgb(GLINT)
    else:
        pairs = REST[cut]
        if state == 2 and cut == 'shop':
            pairs = (pairs[0], ('#5c5342', '#5c5342'))
        for i, (high, low) in enumerate(pairs):
            art[(row == i) & upper] = rgb(high)
            art[(row == i) & ~upper] = rgb(low)
    outline = Image.fromarray(np.where(row >= 0, 255, 0).astype('uint8'))
    return Image.fromarray(np.clip(art, 0, 255).astype('uint8'), 'RGB'), outline, (row >= 0) & (row < count)


def blank(size, cut):
    """An unavailable key: bare cream stock in the key's outline."""
    w, h = size
    grain = Random(1931)
    page = Image.new('RGB', size)
    light, dark = rgb(BLANK[0]), rgb(BLANK[1])
    page.putdata([tuple(round(v) for v in dark+(light-dark)*grain.random()) for _ in range(w*h)])
    return page, Image.fromarray(np.where(depth(size, cut) >= 0, 255, 0).astype('uint8'))
