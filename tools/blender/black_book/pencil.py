# SPDX-License-Identifier: GPL-3.0-or-later
"""Draws a photographed scene (scenes.py) in graphite, the way it is done by hand. tools/make_black_book_art.py runs it.

First a little rubbed graphite for the soft tones. Then the shading: strokes laid side by side with the pressure of the
hand following the light, a second and a third layer across them where it is dark. Last the outlines, line by line,
harder on the shaded side of an edge and lighter where the light eats it. The tooth of the paper breaks all of it up.
"""
import numpy as np

SIZE = 592           # four samples a side for a drawing of 148 pixels; the photographs are twice this


def blur(a, r):
    """A soft average over about r pixels: three box blurs."""
    k = max(1, int(round(r)))
    if k < 2:
        return a
    for axis in (0, 1)*3:
        pad = [(0, 0), (0, 0)]
        pad[axis] = (k//2+1, k-k//2-1)
        c = np.cumsum(np.pad(a, pad, 'edge'), axis)
        c = np.moveaxis(c, axis, 0)
        a = np.moveaxis((c[k:]-c[:-k])/k, 0, axis)
    return a


def shrink(a, n):
    k = a.shape[0]//n
    return a.reshape(n, k, n, k).mean((1, 3))


def sample(a, x, y):
    h, w = a.shape
    x, y = np.clip(x, 0, w-1.001), np.clip(y, 0, h-1.001)
    i, j = x.astype(int), y.astype(int)
    u, v = x-i, y-j
    return (a[j, i]*(1-u)+a[j, i+1]*u)*(1-v)+(a[j+1, i]*(1-u)+a[j+1, i+1]*u)*v


class Paper:
    def __init__(self, n, seed):
        self.n, self.rnd = n, np.random.default_rng(seed)
        self.lead = np.zeros((n, n))
        g = self.rnd.normal(size=(n, n))
        self.tooth = blur(g, 3)
        self.tooth = self.tooth/self.tooth.std()

    def stroke(self, x, y, width, press):
        """One pull of the pencil along points a pixel or less apart."""
        r = width/2
        k = int(np.ceil(r+1))
        xi, yi = np.floor(x).astype(int), np.floor(y).astype(int)
        places, covers = [], []
        for dy in range(-k, k+1):
            for dx in range(-k, k+1):
                px, py = xi+dx, yi+dy
                on = (px >= 0) & (py >= 0) & (px < self.n) & (py < self.n)
                places.append(py[on]*self.n+px[on])
                covers.append((np.clip(r+.5-np.hypot(px+.5-x, py+.5-y), 0, 1)*press)[on])
        at, c = np.concatenate(places), np.concatenate(covers)
        order = np.argsort(-c, kind='stable')
        at, first = np.unique(at[order], return_index=True)     # the darkest touch of a stroke counts, once
        c = c[order][first]
        lead = self.lead.reshape(-1)
        grip = np.clip(.62+.34*self.tooth.reshape(-1)[at]+.75*c, 0, 1)
        lead[at] += (1-lead[at])*c*grip


def outlines(npz, n):
    """Edges between things and folds within one, with how plain each is: strength 0..1."""
    thing, depth, normal, cover = (npz[k] for k in ('thing', 'depth', 'normal', 'cover'))
    depth = np.where(depth > 1e4, 1e4, depth)
    s = np.zeros(thing.shape)
    for axis in (0, 1):
        a = [slice(None)]*2
        b = [slice(None)]*2
        a[axis], b[axis] = slice(1, None), slice(None, -1)
        a, b = tuple(a), tuple(b)
        other = (np.round(thing[a]) != np.round(thing[b])).astype(float)
        step = np.abs(depth[a]-depth[b])/np.minimum(depth[a], depth[b])
        fold = 1-np.clip((normal[a]*normal[b]).sum(-1), -1, 1)
        both = np.minimum(cover[a], cover[b]) > .5
        e = np.maximum.reduce([other*.62*(step > .0008), np.clip(step*28-.25, 0, 1), np.clip(fold*1.5-.18, 0, .7)*both])
        s[a] = np.maximum(s[a], e)
    k = thing.shape[0]//n
    return s[:n*k, :n*k].reshape(n, k, n, k).max((1, 3))


def thin(mask):
    """Zhang and Suen's thinning to lines one pixel wide."""
    m = np.pad(mask.astype(np.uint8), 1)
    while True:
        changed = 0
        for step in (0, 1):
            p = [np.roll(m, s, (0, 1)) for s in ((1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1), (1, 1))]
            b = sum(q.astype(int) for q in p)
            a = sum(((p[i] == 0) & (p[(i+1) % 8] == 1)).astype(int) for i in range(8))
            c = (p[0]*p[2]*p[4], p[2]*p[4]*p[6]) if step == 0 else (p[0]*p[2]*p[6], p[0]*p[4]*p[6])
            kill = (m == 1) & (b >= 2) & (b <= 6) & (a == 1) & (c[0] == 0) & (c[1] == 0)
            m[kill] = 0
            changed += int(kill.sum())
        if not changed:
            return m[1:-1, 1:-1].astype(bool)


def follow(m):
    """The lines of a thinned mask as chains of pixels."""
    left = set(zip(*np.nonzero(m)))
    around = [(-1, 0), (0, 1), (1, 0), (0, -1), (-1, 1), (1, 1), (1, -1), (-1, -1)]
    links = lambda p: [q for q in ((p[0]+a, p[1]+b) for a, b in around) if q in left]
    ends = sorted(left, key=lambda p: len(links(p)))
    for p in ends:
        if p not in left:
            continue
        chain = [p]
        left.discard(p)
        way = None
        while True:
            nexts = links(chain[-1])
            if not nexts:
                break
            if way is not None:
                nexts.sort(key=lambda q: -((q[0]-chain[-1][0])*way[0]+(q[1]-chain[-1][1])*way[1]))
            q = nexts[0]
            left.discard(q)
            chain.append(q)
            t = chain[max(0, len(chain)-7)]
            way = (q[0]-t[0], q[1]-t[1])
        if len(chain) >= 7:
            yield np.array(chain, float)


def ease(chain, r):
    """The hand rounds off the pixels."""
    k = min(r, (len(chain)-1)//2)
    if k < 1:
        return chain
    pad = np.concatenate([2*chain[0]-chain[k:0:-1], chain, 2*chain[-1]-chain[-2:-k-2:-1]])
    w = np.hanning(2*k+3)[1:-1]
    w /= w.sum()
    return np.stack([np.convolve(pad[:, i], w, 'valid') for i in (0, 1)], 1)


def draw(npz, seed=1, weight=.40, fade=(.12, .10, .12, .14)):
    """fade: how far in from the left, top, right and bottom the drawing dies away into bare paper.
    weight: how grey the whole is, from 0 to 1."""
    n = SIZE
    paper = Paper(n, seed)
    rnd = paper.rnd
    cover = shrink(npz['cover'], n)
    look = np.clip(shrink(np.clip(npz['grey'], 0, 1)**(1/2.2), n), 0, 1)
    lit = look[cover > .5]
    low, high = np.percentile(lit, 1), np.percentile(lit, 96)
    plain = 1-np.clip((look-low)/(high-low), 0, 1)
    light, heavy = 3., .5                               # he squints until the whole has the right weight
    for _ in range(20):
        gamma = (light+heavy)/2
        light, heavy = (gamma, heavy) if (plain[cover > .5]**gamma).mean() < weight else (light, gamma)
    dark = plain**gamma*cover
    # it dies away at the sides
    yy, xx = np.mgrid[0:n, 0:n]/(n-1)
    side = np.ones((n, n))
    for d, f in zip((xx, yy, 1-xx, 1-yy), fade):
        if f:
            side = np.minimum(side, d/f)
    keep = np.clip((side-.15)/.7, 0, 1)**1.4
    full = dark
    dark = dark*keep
    # rubbed graphite: the soft tone under it all, with the detail worked in with the point
    soft = .5*blur(dark, 3)+.5*dark
    fine = np.clip(dark-blur(dark, 8), -.5, .5)
    paper.lead = np.clip((.58*soft**1.1+.16*np.clip(soft-.55, 0, 1)/.45+.35*fine)*np.clip(.93+.13*paper.tooth, 0, 2), 0, 1)
    # the shading, layer over layer
    tone = blur(full, 3)
    for angle, gap, width, start, power, long in ((-56, 9.5, 4.2, .10, .42, 110), (-48, 5.2, 2.6, .30, .44, 80), (-74, 8.0, 3.8, .52, .55, 70), (12, 8.5, 3.8, .72, .50, 60)):
        t = np.radians(angle)
        along, over = np.array([np.cos(t), np.sin(t)]), np.array([-np.sin(t), np.cos(t)])
        reach = n*.75
        d = -reach
        while d < reach:
            s = -reach+rnd.uniform(0, long)
            while s < reach:
                length = long*rnd.uniform(.55, 1.25)
                u = np.arange(0, length, .8)
                bow = rnd.normal(0, .018)
                off = d+rnd.normal(0, gap*.13)+bow*(u-length/2)**2/length+rnd.normal(0, .012)*u
                x = n/2+along[0]*(s+u)+over[0]*off
                y = n/2+along[1]*(s+u)+over[1]*off
                inside = (x > -4) & (y > -4) & (x < n+4) & (y < n+4)
                if inside.any():
                    # each stroke stops where the hand happened to lift
                    here = np.clip((sample(side, x, y)-rnd.uniform(.05, .75))*5, 0, 1)
                    want = np.clip((sample(tone, x, y)-start)/(1-start), 0, 1)*here
                    ends = np.clip(np.minimum(u, length-u)/9, 0, 1)
                    press = power*want**.8*ends*rnd.uniform(.75, 1.15)*inside
                    if press.max() > .03:
                        on = press > .012
                        paper.stroke(x[on], y[on], width*rnd.uniform(.85, 1.15), press[on])
                s += length*rnd.uniform(.88, 1.02)
            d += gap*rnd.uniform(.86, 1.14)
    # the outlines
    edge = outlines(npz, n)
    nearby = blur(dark, 9)
    crowd = blur((edge > .3).astype(float), 9)              # where lines crowd, each is lighter
    for chain in follow(thin(edge > .3)):
        power = np.array([edge[int(a), int(b)] for a, b in chain])
        line = ease(chain, 5)
        u = np.arange(len(line), dtype=float)
        sway = ease(rnd.normal(0, 1, (len(line), 2)), 14)*1.6
        line = line+.5+sway
        # points closer than a pixel
        t = np.arange(0, len(line)-1, .6)
        y, x = np.interp(t, u, line[:, 0]), np.interp(t, u, line[:, 1])
        p = np.interp(t, u, ease(np.stack([power, power], 1), 8)[:, 0])
        shade = sample(nearby, x, y)
        ends = np.clip(np.minimum(t, t[-1]-t+.01)/12, .25, 1)
        busy = np.clip(1.35-2.1*sample(crowd, x, y), .22, 1)
        press = np.clip((.26+.66*shade)*(.40+.70*p), 0, .95)*ends*sample(keep, x, y)*busy
        paper.stroke(x, y, 2.0+2.4*float(shade.mean())*float(busy.mean()), press)
    return np.clip(paper.lead, 0, 1)
