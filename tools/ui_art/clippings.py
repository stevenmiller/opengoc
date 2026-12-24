# SPDX-License-Identifier: GPL-3.0-or-later
"""Torn newsprint for the Resources pages: motor and gun advertisements with a sepia studio photograph per row.

The photographs show only the empty studio. The game lays the live vehicle or weapon over each one.
Boxes are in pixels of the 800 book and scale with the page.
"""
from random import Random

from PIL import Image, ImageChops, ImageDraw, ImageFilter
import numpy as np

import kit
from layout import STOCK_PHOTOS

# Under a row picture the print is this warm grey, so that its soft edge does not show as a halo.
GROUND = (205, 189, 153)
# Slips as (left, top, right, bottom, torn edges), photographs, and the blocks of small type.
PAGES = {
    0: ((317, 343), [(0, 0, 317, 343, 'b')], [(8, 20, 309, 317)], [(8, 6, 180, 14), (10, 322, 120, 338), (190, 322, 306, 336)]),
    13: ((283, 475), [(2, 0, 278, 158, 'r'), (0, 150, 283, 316, 'r'), (3, 308, 276, 475, 'r')],
         [(24, 14, 240, 138), (24, 166, 240, 298), (24, 322, 240, 452)],
         [(246, 12, 272, 142), (246, 170, 274, 304), (246, 326, 268, 462), (26, 143, 238, 149), (26, 302, 238, 308), (26, 458, 238, 466)]),
    12: ((215, 358), [(6, 0, 194, 62, 'r'), (4, 58, 206, 120, 'r'), (7, 116, 196, 180, 'r'), (2, 175, 200, 239, 'r'),
                      (6, 234, 213, 299, 'r'), (3, 295, 197, 358, 'r')],
         STOCK_PHOTOS[12], []),
    14: ((249, 254), [(3, 0, 246, 87, 'r'), (0, 83, 228, 168, 'r'), (5, 164, 218, 254, 'r')],
         STOCK_PHOTOS[14], [(128, 68, 226, 78), (128, 150, 210, 158), (128, 236, 204, 246)]),
    15: ((235, 323), [(6, 0, 233, 108, 'l'), (0, 103, 230, 214, 'l'), (8, 209, 235, 323, 'l')],
         STOCK_PHOTOS[15],
         [(16, 8, 226, 32), (14, 112, 222, 134), (22, 218, 228, 236)]),
}


def studio(w, h, seed):
    """A draped backcloth and a boarded floor in brown photographic tones."""
    y, x = np.mgrid[:h, :w].astype(np.float32)
    u, v = x/max(1, w), y/max(1, h)
    fold = np.sin(u*(23+seed % 5*3) + .7*np.sin(u*9+seed))*.5 + .28*np.sin(u*61+seed)
    wall = .80 + .13*fold - .22*np.abs(u-.5)
    floor = .97 - .10*np.abs(u-.5) - .07*(np.sin((v-.7)*70/(.4+v)) > .72)
    edge = np.clip((v-.70)*26, 0, 1)
    light = (wall*(1-edge) + floor*edge)*(1 - .30*((u-.5)**2 + (v-.5)**2)*2)
    light += np.random.default_rng(seed).normal(0, .018, light.shape)
    dark, pale = np.array((58, 44, 28), np.float32), np.array((240, 226, 190), np.float32)
    t = np.clip((light-.35)/.72, 0, 1)[..., None]
    return Image.fromarray(np.clip(dark + (pale-dark)*t, 0, 255).astype(np.uint8))


def torn(size, box, sides, rng, k):
    """The outline of a slip: cut straight on most sides, ragged where it left the page."""
    x0, y0, x1, y1 = box
    mask = Image.new('L', size)

    def run(a, b, axis, at, rough):
        points, t = [], a
        drift = 0.0
        while (t < b) if b > a else (t > b):
            drift = .82*drift + rng.gauss(0, 1.5*k if rough else .12*k)
            off = at + (drift if rough else 0)
            points.append((t, off) if axis == 'x' else (off, t))
            t += (2.2*k if rough else 9*k)*(1 if b > a else -1)
        return points
    pull = 7*k
    lines = (run(x0, x1, 'x', y0, False) + run(y0, y1, 'y', x1-(pull if 'r' in sides else 0), 'r' in sides)
             + run(x1-(pull if 'r' in sides else 0), x0, 'x', y1-(pull if 'b' in sides else 0), 'b' in sides)
             + run(y1, y0, 'y', x0+(pull if 'l' in sides else 0), 'l' in sides))
    ImageDraw.Draw(mask).polygon(lines, 255)
    return mask


def small_type(d, box, rng, k):
    """Lines of words that spell nothing, justified to their column."""
    x0, y0, x1, y1 = box
    y = y0
    while y + 1.6*k <= y1:
        x = x0 if rng.random() > .12 else x0+8*k
        end = x1 if y + 6*k <= y1 else x0 + (x1-x0)*.6
        while x < end-3*k:
            word = min(rng.uniform(4, 15)*k, end-x)
            d.rectangle((x, y+rng.uniform(0, .3)*k, x+word, y+1.9*k), rng.choice(('#4b4943', '#5c5a54', '#3f3d39')))
            x += word + 2.4*k
        y += 4.4*k


def page(index, w, h, seed):
    (bw, bh), slips, photos, blocks = PAGES[index]
    ss = 3
    k = ss*w/bw
    kx, ky = ss*w/bw, ss*h/bh
    rng = Random(seed)

    def fit(box):
        return box[0]*kx, box[1]*ky, box[2]*kx, box[3]*ky
    size = (w*ss, h*ss)
    image = Image.new('RGBA', size)
    print_ink = Image.new('RGBA', size)
    d = ImageDraw.Draw(print_ink)
    for block in blocks:
        small_type(d, fit(block), rng, k)
    paper = Image.fromarray(np.clip(kit.stock(w, h, seed, (222, 220, 209), (186, 182, 168))*255, 0, 255).astype(np.uint8)).resize(size, Image.Resampling.BICUBIC)
    for n, slip in enumerate(slips):
        mask = torn(size, fit(slip[:4]), slip[4], rng, k)
        shade = Image.new('RGBA', size, '#2f2a20')
        shade.putalpha(ImageChops.offset(mask, round(1.2*k), round(1.8*k)).filter(ImageFilter.GaussianBlur(1.6*k)).point(lambda a: a*46//100))
        # A slip throws its shade only on the one below it, never on the page.
        if n:
            shade.putalpha(ImageChops.multiply(shade.getchannel('A'), image.getchannel('A')))
            image.alpha_composite(shade)
        leaf = paper.convert('RGBA')
        # Torn fibres show paler along the rip, and the sheet curls into its own shade.
        core = mask.filter(ImageFilter.MinFilter(2*round(k)+1))
        rim = ImageChops.subtract(mask, core)
        leaf.paste(Image.new('RGBA', size, '#f6f3e8'), (0, 0), rim)
        curl = ImageChops.subtract(core, core.filter(ImageFilter.GaussianBlur(3.4*k)))
        leaf.paste(Image.new('RGBA', size, '#8f8a78'), (0, 0), curl.point(lambda a: a*58//100))
        leaf.putalpha(mask)
        image.alpha_composite(leaf)
        x0, y0, x1, y1 = (round(v) for v in fit(slip[:4]))
        ink = Image.new('RGBA', size)
        ink.paste(print_ink.crop((max(0, x0), max(0, y0), x1, y1)), (max(0, x0), max(0, y0)))
        ink.putalpha(ImageChops.multiply(ink.getchannel('A'), core))
        image.alpha_composite(ink)
        for m, photo in enumerate(photos):
            a, b, c, e = (round(v) for v in fit(photo))
            if y0 <= (b+e)/2 < y1:
                image.paste(studio(c-a, e-b, seed+7*m), (a, b))
                ImageDraw.Draw(image).rectangle((a, b, c, e), outline='#4a3b27', width=max(1, round(.5*k)))
    out = image.convert('RGBa').resize((w, h), Image.Resampling.BOX).convert('RGBA')
    out.putalpha(out.getchannel('A').point(lambda a: 255 if a >= 128 else 0))
    return out
