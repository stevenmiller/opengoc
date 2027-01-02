# SPDX-License-Identifier: GPL-3.0-or-later
"""Original synthesis plus recorded blasts (see third_party/ATTRIBUTION.md).

Source: GPL-3.0-or-later. Generated recordings: CC0-1.0.
"""
from pathlib import Path

import numpy as np

RATE = 22050
TAU = 2 * np.pi


def clock(seconds):
    return np.arange(round(seconds * RATE)) / RATE


def tone(hz, t):
    return np.sin(TAU * hz * t)


def band(rng, t, low, high):
    """Seeded, periodic noise with four-pole skirts on either side."""
    f = np.fft.rfftfreq(len(t), 1 / RATE)
    response = 1 / np.sqrt((1 + (low / np.maximum(f, 1))**8) * (1 + (f / high)**8))
    response[0] = 0
    x = np.fft.irfft(np.fft.rfft(rng.standard_normal(len(t))) * response, n=len(t))
    return x / x.std()


def env(t, attack, decay):
    return -np.expm1(-t / attack) * np.exp(-t / decay)


def put(dst, start, src):
    i = round(start * RATE)
    dst[i:i+len(src)] += src[:len(dst)-i]


def contact(rng, pitch, length=.09):
    t = clock(length)
    body = tone(pitch, t) + .52*tone(pitch*1.76, t) + .24*tone(pitch*3.12, t)
    return body*env(t, .00024, length/9) + .52*band(rng, t, 1300, 7600)*env(t, .0001, .002)


def click(rng):
    x = np.zeros_like(clock(.14))
    put(x, .003, contact(rng, 830))
    put(x, .035, .65*contact(rng, 1460, .066))
    return x


def leaf(rng):
    t = clock(.59)
    x = .34*band(rng, t, 300, 980)*np.exp(-((t-.23)/.11)**2)
    x += .14*band(rng, t, 2600, 8200)*np.exp(-((t-.31)/.13)**2)*(1+.42*tone(19, t))
    for start, hz, gain in [(.01, 670, .26), (.12, 540, .19), (.35, 340, .28), (.445, 164, .58)]:
        put(x, start, gain*contact(rng, hz))
    for start in rng.uniform(.045, .48, 43):
        put(x, start, .035*contact(rng, rng.uniform(990, 2100), .028))
    return x


def alley(rng, dry):
    """Brick-wall returns plus a scattered, darker tail."""
    x = dry.copy()
    for delay, gain in [(.043, .27), (.086, -.13), (.152, .12), (.267, .06)]:
        put(x, delay, gain*dry)
    for delay in rng.uniform(.06, .56, 38):
        put(x, delay, rng.uniform(-.065, .065)*np.exp(-delay*6)*dry)
    return x


def report(rng, heavy=False):
    t = clock(1.24 if heavy else .84)
    # Pressure pulse followed by a brief crack and a lower, wider gas roar.
    # Keep the reflections darker than the direct sound even in a burst.
    u = t / (rng.uniform(.90, 1.10)*(.0022 if heavy else .00135))
    x = 2.5*(1-u)*np.exp(-u)
    x += 1.35*band(rng, t, 1050, 8500)*env(t, .00008, .009 if heavy else .004)
    x += band(rng, t, 85, 780 if heavy else 1650)*env(t, .00048, .048 if heavy else .023)
    x += .66*band(rng, t, 65, 230)*env(t, .001, .078 if heavy else .043)
    if heavy:
        put(x, .012, .51*band(rng, t, 120, 2200)*env(t, .001, .065))
        for at, f in [(.49, 437), (.535, 990), (.67, 510), (.689, 1120)]:
            put(x, at, .19*contact(rng, f))
    else:
        put(x, .071, .17*contact(rng, 1450))
    dry = np.tanh(1.28*x)
    reflected = alley(rng, dry) - dry
    wall = np.convolve(reflected, [.12, .23, .3, .23, .12], mode='same')
    air = band(rng, t, 220, 2400)*env(t, .046, .19 if heavy else .135)
    return dry + wall + .21*air


def automatic_parts(rng):
    # A pair of alternating reports. Fold each reflection back into the
    # next cycle; after release, play the still-decaying reflections once.
    period = round(.166*RATE)
    pair = np.zeros(period*7)
    for at, gain in [(0, 1), (.081, .87)]:
        put(pair, at, gain*report(rng))
        put(pair, at+.045, .24*contact(rng, 970))
    blocks = pair.reshape(-1, period)
    residual = np.cumsum(blocks[::-1], axis=0)[::-1]
    return residual[0], residual[1:].ravel()


def burst(rng):
    loop, tail = automatic_parts(rng)
    return np.concatenate([loop, loop, loop, tail])


def window():
    """Recorded window break (CC0, see third_party/ATTRIBUTION.md); ready-to-mix PCM."""
    x = np.fromfile(Path(__file__).with_name('third_party')/'window.pcm', dtype='<i2')
    if len(x) != 56910:
        raise ValueError('unexpected window sample length')
    return x


def blast(short_tail=False, explosion='a'):
    """Ready-to-mix PCM. Both markers retain their original pack buffer duration."""
    filename = {'a': 'explosion.pcm', 'b': 'debris.pcm'}[explosion]
    x = np.fromfile(Path(__file__).with_name('third_party')/filename, dtype='<i2')
    if len(x) != round(2.95*RATE):
        raise ValueError('unexpected explosion sample length')
    if short_tail:
        # Same attack, quicker falloff. Do not add a separate glass layer.
        n = round(.95*RATE)
        x[-n:] = np.rint(x[-n:]*np.linspace(1, 0, n)**2)
    return x


def hearth(rng):
    t = clock(4)
    x = .11*band(rng, t, 65, 310)*(1+.35*tone(.75, t)+.19*tone(2, t))
    x += .042*band(rng, t, 950, 4700)*(1+.22*tone(1.25, t))
    for at in rng.uniform(0, 3.93, 130):
        s = clock(.06)
        pop = band(rng, s, 410, rng.uniform(1400, 8000))*env(s, .00012, rng.uniform(.001, .008))
        put(x, at, (.05+.52*rng.random()**4)*pop)
    return x


def motor(rng, moving):
    t = clock(4.6 if moving else 3)
    # Four-stroke, four cylinders. Integral cycles of idle flutter close the loop.
    if moving:
        r = (t-2.22)*2.65
        distance = np.sqrt(1+r*r)
        rate = (54+3*t-9*(t>1.48))*(1-.085*r/distance)
    else:
        rate = 20 + .4*tone(1, t) + .65*tone(4/3, t)
    phase = TAU*np.cumsum(rate)/RATE
    x = sum(np.sin(k*phase+.07*k*k)/k**.48 for k in range(1, 18))
    x *= .85+.13*np.sin(phase/4)+.08*np.cos(phase/2)
    x += .85*band(rng, t, 65, 172)*(.55+.42*np.cos(phase))
    x += .23*band(rng, t, 420, 1800)*(.6+.37*np.sin(phase/2))
    if moving:
        x = np.tanh(x*.7)/distance + .26*band(rng, t, 800, 3700)/distance**1.7
        x *= np.sin(np.pi*t/4.6)**1.3
    return x


def shoes(rng):
    x = np.zeros_like(clock(2.65))
    t = clock(.29)
    for i, at in enumerate([.04, .445, .89, 1.307, 1.743, 2.142]):
        heel = .52*band(rng, t, 95, 300)*env(t, .001, .035)
        heel += .18*band(rng, t, 1400, 5100)*env(t, .006, .044)
        put(x, at, heel)
        put(x, at, .65*contact(rng, 234+37*(i%2)))
        put(x, at+.087+.014*(i%2), .31*contact(rng, 370))
    return x


def whistle(rng):
    x = np.zeros_like(clock(1.85))
    for at, duration in [(.03, .34), (.53, .83)]:
        t = clock(duration)
        wind = (1-np.exp(-t/.018))*(1-np.exp(-(duration-t)/.038))
        a = np.cumsum(1790+270*wind+11*tone(8.2, t))*TAU/RATE
        y = np.sin(a)+.72*np.sin(a*1.052)+.16*np.sin(2*a)+.23*band(rng, t, 1700, 5300)
        put(x, at, .43*y*wind*(.94+.06*tone(22, t)))
    return alley(rng, x)


def till(rng):
    x = np.zeros_like(clock(1.92))
    put(x, .004, .92*contact(rng, 386))
    for i in range(7):
        put(x, .095+.027*i, .29*contact(rng, 1050-60*i))
    put(x, .283, .91*contact(rng, 175, .22))
    t = clock(1.53)
    bell = sum(a*tone(hz, t)*env(t, .001, d) for hz, a, d in
               [(1532, .45, .37), (1540, .25, .35), (3175, .23, .17), (4510, .12, .056)])
    put(x, .219, bell)
    for at in [.309, .33, .365, .437, .48]:
        put(x, at, .23*contact(rng, rng.uniform(1400, 2700), .16))
    return x


SYNTH = {
    'click': click, 'page': leaf, 'pistol': report, 'burst': burst,
    'shotgun': lambda r: report(r, True), 'fire': hearth,
    'idle': lambda r: motor(r, False), 'pass': lambda r: motor(r, True),
    'steps': shoes, 'whistle': whistle, 'till': till,
}


EFFECTS = (*SYNTH, 'blast')


def render(name):
    if name == 'blast':
        return blast()
    rng = np.random.default_rng(int.from_bytes(name.encode('ascii'), 'little'))
    x = SYNTH[name](rng)
    if name != 'burst':
        x -= x.mean()
    if name not in ('idle', 'fire', 'burst'):
        x[:12] *= np.linspace(0, 1, 12)
        x[-480:] *= np.linspace(1, 0, 480)
    # Leave headroom and tame sustained, bright cues relative to impacts.
    peak = {'whistle': .31, 'idle': .51, 'click': .64, 'pass': .65}.get(name, .85)
    return np.rint(x*(32767*peak/np.max(np.abs(x)))).astype('<i2')
