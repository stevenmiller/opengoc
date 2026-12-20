# SPDX-License-Identifier: GPL-3.0-or-later
"""OpenGOC effects bank. Only slot numbers come from the reader contract.

Source GPL-3.0-or-later; compositions and synthesized audio CC0-1.0.
The blast slots share one CC0 or CC BY recording, slot 4A is a CC0 window break, the car and
truck engines (slots 2, 3, 5) are CC0 recordings and the loading construction cues are cut from CC BY 3.0 and CC BY 4.0
recordings. See third_party/ATTRIBUTION.md.
"""
from pathlib import Path
import struct
import wave

import numpy as np

from make_placeholder_pack import raw_paths
from . import effects as fx
from .effects import RATE, TAU, band, clock, contact, env, put, tone


UNUSED = {0x0F, 0x13, 0x14, 0x1B, 0x26, 0x2F, 0x3B, 0x3F, 0x49}
MOTORS = {0, 2, 3, 5, 6, 0x11, 0x12}
LOOPS = MOTORS | {0x2A, 0x3C, 0x2E, 0x45}
ROAD = MOTORS | {1, 4, 0x0E, 0x10, 0x15, 0x45}
# Auditory scenery, not assertions about the installed recordings.
PLACES = {
    7: 'breeze', 8: 'birds', 9: 'street', 10: 'rain', 11: 'wings',
    12: 'till', 13: 'shutter', 0x16: 'bottles', 0x17: 'leaves', 0x18: 'finch',
    0x19: 'piano', 0x1A: 'clock', 0x1C: 'bell', 0x1D: 'typewriter',
    0x1E: 'lathe', 0x1F: 'press', 0x20: 'shop', 0x21: 'boiler', 0x22: 'cups',
    0x23: 'freight', 0x24: 'crane', 0x25: 'slipway', 0x46: 'harbour',
    0x47: 'pulleys', 0x48: 'workbench',
}


def pcm(x, peak=.76, loop=False):
    x = x - x.mean()
    if not loop:
        x[:14] *= np.linspace(0, 1, 14)
        x[-500:] *= np.linspace(1, 0, 500)
    return np.rint(x*(32767*peak/np.max(np.abs(x)))).astype('<i2')


def bell(hz, seconds):
    t = clock(seconds)
    return sum(a*tone(hz*r, t)*env(t, .001, seconds*d) for r, a, d in
               [(1, .75, .18), (1.009, .39, .16), (2.55, .26, .08), (4.08, .14, .036)])


def pipe(rng, hz, seconds, chord):
    t = clock(seconds)
    attack = 1-np.exp(-t/.024)
    wind = attack*(1-np.exp(-(seconds-t)/.054))
    phase = TAU*np.cumsum(hz*(.91+.09*wind+.006*tone(5, t)))/RATE
    y = sum(np.sin(r*phase)+.32*np.sin(2*r*phase)+.17*np.sin(3*r*phase) for r in chord)
    return (np.tanh(y*.76) + .057*band(rng, t, hz, hz*6))*wind


def machines(rng, name):
    t = clock(2.4)
    if name in ('lathe', 'saw', 'crane', 'pulleys'):
        hz = {'lathe': 360, 'saw': 720, 'crane': 127, 'pulleys': 211}[name]
        cycle = np.sin(np.pi*t/2.4)**2
        p = TAU*hz/RATE*np.cumsum(.72+.33*cycle+.02*tone(6, t))
        whine = np.sin(p) + .47*np.sin(3*p) + .19*np.sin(5*p)
        return (.49*whine+band(rng, t, hz, hz*4))*(.6+.4*tone(11, t))*cycle
    if name in ('bulldozer', 'excavator', 'freight'):
        rev = {'bulldozer': 19, 'excavator': 27, 'freight': 14}[name]
        p = TAU*rev/RATE*np.cumsum(1+.24*tone(.37, t))
        y = np.tanh(1.3*np.sin(p)+np.sin(p*4)+.44*np.cos(7*p))
        y += band(rng, t, 67, 397)*(.4+.32*np.cos(p))
        for at in np.arange(.09, 2.36, 2/rev):
            put(y, at, .83*contact(rng, rng.uniform(310, 720)))
        return y*np.sin(np.pi*t/2.4)
    period, hz = {'hammering': (.44, 309), 'press': (.71, 82), 'jackhammer': (.077, 120),
                  'workbench': (.28, 575), 'typewriter': (.13, 1470), 'shutter': (.054, 420)}[name]
    y = np.zeros_like(t)
    for at in np.arange(.025, 2.21, period):
        put(y, at+rng.uniform(0, period*.14), contact(rng, hz*rng.uniform(.92, 1.08), .17))
        put(y, at+.039, .35*contact(rng, hz*1.7))
    if name == 'typewriter':
        put(y, 2.07, .8*bell(1275, .33))
    return y


def scenery(rng, name):
    if name == 'till':
        return fx.till(rng)
    if name == 'harbour':
        return pipe(rng, 104, 2.3, (1, 1.49))
    if name in ('clock', 'shop', 'bell'):
        return bell({'clock': 318, 'shop': 1260, 'bell': 551}[name], 2.1)
    if name in ('cups', 'bottles'):
        y = np.zeros_like(clock(1.9))
        for at in sorted(rng.uniform(.02, 1.44, 7)):
            put(y, at, bell(rng.uniform(1090, 1920) if name == 'cups' else rng.uniform(460, 760), .36))
        return y
    if name == 'piano':
        y = np.zeros_like(clock(2.7))
        for i, hz in enumerate([330, 392, 494, 587, 523, 494, 392, 330]):
            put(y, .276*i, bell(hz, .77))
        return y
    if name in ('finch', 'birds'):
        y = np.zeros_like(clock(2.6))
        for at in [.062, .24, .59, 1.47, 1.62, 1.82]:
            t = clock(.15)
            p = rng.uniform(1700, 2900)*(t+.004*tone(7, t))
            put(y, at, np.sin(TAU*p)*np.sin(np.pi*t/.15)**2)
        return y
    if name in ('breeze', 'leaves', 'rain', 'street', 'wings', 'slipway', 'boiler'):
        lo, hi, flutter = {'breeze': (85, 420, .54), 'leaves': (670, 2700, 1.25),
                           'rain': (610, 6700, .33), 'street': (120, 720, .9),
                           'wings': (160, 2520, 6), 'slipway': (110, 1880, .65),
                           'boiler': (1650, 6900, .22)}[name]
        t = clock(3.2)
        y = band(rng, t, lo, hi)*(.56+.42*tone(flutter, t))*np.sin(np.pi*t/3.2)
        if name in ('rain', 'slipway'):
            for at in rng.uniform(0, 3, 79):
                put(y, at, .64*contact(rng, rng.uniform(660, 1910), .055))
        return y
    return machines(rng, name)


def recorded(name):
    """A 3.5-second engine loop cut from a CC0 recording (third_party/ATTRIBUTION.md), blended across the join;
    ready-to-mix PCM."""
    x = np.fromfile(Path(__file__).with_name('third_party')/name, dtype='<i2')
    if len(x) != 77175:
        raise ValueError(f'unexpected length of {name}')
    return x


def car():
    """An old car pulling away slowly, cut where the pitch holds steady."""
    return recorded('car.pcm')


def tram(rng):
    """An electric streetcar on the move: gear and motor whine over the hum of wheels on rails, with no wheel-joint
    beat (the train's sound). Every part repeats a whole number of times in the four seconds, so the loop joins."""
    t = clock(4)
    # Speed sways a little, twice per loop; the gear whine and the motor below it follow.
    phase = TAU*(465*t - 465*.004*2/TAU*np.cos(TAU*t/2))
    gear = np.sin(phase) + .35*np.sin(2*phase) + .12*np.sin(3*phase)
    motor = np.sin(phase/3) + .4*np.sin(2*phase/3)
    whine = (.8 + .2*np.sin(TAU*t/4))*(.32*gear + .22*motor)
    wheels = band(rng, t, 60, 380)
    rails = .16*band(rng, t, 900, 1500)*(.8 + .2*np.cos(TAU*t/2))
    wire = .05*band(rng, t, 3000, 6500)*(1 + .3*np.sin(TAU*t/4))
    return wheels + rails + wire + whine


def gong(hz, seconds):
    """The driver's foot gong: two quick strikes of a brass bell."""
    y = np.zeros_like(clock(seconds))
    put(y, 0, bell(hz, seconds))
    put(y, .21, .8*bell(hz, seconds - .21))
    return y


def klaxon(rng, seconds=.86):
    """A 1920s electric motor horn, "ah-oo-gah".

    A toothed wheel on the motor shaft slaps the steel diaphragm once per tooth,
    so the pitch follows the motor: a quick run-up, a short hold at the top,
    then the motor coasts down when the button is let go. The trumpet's fixed
    resonances turn the sweep into the vowel; a little rattle rides on top.
    """
    t = clock(seconds)
    rise = 1 - np.exp(-t/.12)
    coast = np.clip((t-.55)/(seconds-.55), 0, 1)
    hz = 160 + 300*rise - 170*coast**1.3
    phase = TAU*np.cumsum(hz*(1 + .006*band(rng, t, 20, 90)))/RATE
    buzz = sum(np.sin(n*phase)/n**.55*(n*hz < .45*RATE) for n in range(1, 48))
    buzz = np.tanh(1.4*buzz/np.max(np.abs(buzz)))
    f = np.fft.rfftfreq(len(t), 1/RATE)
    bell = sum(g/(1 + ((f-hz0)/width)**2) for hz0, g, width in ((640, 1, 170), (1250, .75, 260), (2500, .4, 520)))
    shape = bell/(1 + (230/np.maximum(f, 1))**4)/(1 + (f/5200)**6)
    y = np.fft.irfft(np.fft.rfft(buzz)*shape, n=len(t))
    y += .025*np.max(np.abs(y))*band(rng, t, 1800, 5200)*(.5 + .5*np.sin(phase))
    return y*(1 - np.exp(-t/.012))*np.clip((seconds-t)/.2, 0, 1)**1.5


def transport(rng, slot):
    if slot == 0:
        return tram(rng)
    if slot == 1:
        return gong(702, 1.4)
    if slot == 4:
        # The car horn: an "ah-oo-gah" motor horn of the period (owner play-test 2026-12-20: the old two-pipe
        # tone sounded like a fart).
        return klaxon(rng)
    if slot == 0x10:
        return pipe(rng, 326, 1.42, (1, 1.22, 1.5))
    if slot == 0x45:
        t = clock(3)
        phase = TAU*520*t - 438*np.cos(TAU*t/3)
        return np.sin(phase)+.49*np.sin(2*phase)+.12*np.sin(4*phase)
    if slot in (0x0E, 0x15):
        t = clock(.88)
        hz = 530 if slot == 0x0E else 1240
        y = tone(hz, t+.12*t*t)+.48*band(rng, t, hz*.79, hz*1.6)
        return y*np.sin(np.pi*t/.88)**2
    t = clock(3)
    # Integral repetitions of the wheel rhythm prevent a join click.
    cycles, pitch = {6: (14, 95),
                     0x11: (6, 112), 0x12: (9, 183)}[slot]
    pulse = (.5+.5*tone(cycles/3, t))**7
    bed = band(rng, t, 65, 270) + .22*band(rng, t, 350, 2600)
    return bed*(.25+.74*pulse)+.33*tone(pitch, t)+.13*tone(2*pitch, t)


def impact(rng, slot):
    # Foley only: a dropped object and coat movement stand in for cries.
    fall = 0x33 <= slot <= 0x3A
    t = clock(.76 if fall else .43)
    low = band(rng, t, 70, rng.uniform(170, 390))
    cloth = band(rng, t, 340, 2700)
    y = .22*cloth*env(t, .038, .089)
    at = .24 if fall else .052
    put(y, at, low*env(t, .001, .041))
    put(y, at+.074, .47*contact(rng, rng.uniform(210, 570)))
    if slot in (0x41, 0x42):
        put(y, .046, .32*bell(1984, .37))
    return y


def sample(slot, explosion='a'):
    if slot in UNUSED:
        return np.zeros(1, dtype='<i2')
    rng = np.random.default_rng(8900 + slot)
    if slot == 2:
        return car()
    if slot in (3, 5):
        # A large old truck in very low gear: two stretches of one recording, for the two moving states.
        return recorded(f'truck{slot:02}.pcm')
    if slot == 0:
        # Held to the loudness of the other vehicle loops; the whine is brighter than their rumble.
        return pcm(tram(rng), .38, True)
    if slot in ROAD:
        return pcm(transport(rng, slot), .56, slot in LOOPS)
    if slot in PLACES:
        return pcm(scenery(rng, PLACES[slot]), .45)
    if slot in (0x27, 0x28):
        return fx.blast(short_tail=slot == 0x28, explosion=explosion)
    if slot in (0x2A, 0x2B, 0x3C, 0x3D):
        if slot < 0x30:
            burst = fx.render('burst')
            n = round(.166*RATE)
            return burst[:n] if slot == 0x2A else burst[3*n:]
        loop, tail = fx.automatic_parts(np.random.default_rng(321))
        pair = pcm(np.concatenate([loop, tail]), .81, True)
        return pair[:len(loop)] if slot == 0x3C else pair[len(loop):]
    if slot == 0x2C:
        return fx.render('shotgun')
    if slot == 0x2D:
        return fx.render('pistol')
    if slot == 0x2E:
        return fx.render('fire')
    if slot == 0x29:
        y = fx.report(rng)
        put(y, .108, fx.report(rng))
        return pcm(y)
    if slot == 0x3E:
        t = clock(.84)
        tail = band(rng, t, 147, 294)*env(t, .001, .095)
        return pcm(fx.report(rng) + .45*tail)
    if slot == 0x4A:
        return fx.window()
    if 0x30 <= slot <= 0x44:
        return pcm(impact(rng, slot))
    raise ValueError(f'Unassigned sample {slot:#x}')


def bank(explosion='a'):
    # Game reader: 13 u32 header fields, then a 36-byte directory per ID.
    # No streaming cache or modulation tables needed by our software mixer.
    count = 75
    header = struct.pack('<13I', *([0]*8), count, 8, 0, 0, 0)
    directory = bytearray()
    payload = bytearray()
    for i in range(count):
        raw = sample(i, explosion).tobytes()
        if i in PLACES:
            priority, level, radius, copies, divisor = 36, 2350, 530, 0, 81
        elif i in ROAD:
            priority, level, radius, copies, divisor = 18, 3100, 710, 1, 0 if i in LOOPS else 97
        else:
            priority, level, radius, copies, divisor = 4, 4150, 990, 2, 0
        flags = priority | (copies << 8) | ((i in LOOPS) << 16)
        offset = len(header) + count*36 + len(payload)
        directory.extend(struct.pack('<9I', offset, len(raw), i, flags, level, radius, 116,
                                     7 if i in MOTORS else 0, divisor))
        payload.extend(raw)
    return header + directory + payload


def write_effects(root: Path, explosion='a'):
    data = root / 'Data'
    sound = root / 'Sound'
    data.mkdir(exist_ok=True)
    sound.mkdir(exist_ok=True)
    # A quadratic amplitude fader sampled at the mixer's 5,000 positions.
    curve = np.maximum(-10000, np.rint(4000*np.log10(np.maximum(1, np.arange(5000))/4999)))
    (data/'Log.dat').write_bytes(curve.astype('<i2').tobytes())
    (sound/'Sound.dat').write_bytes(bank(explosion))
    rng = np.random.default_rng(358)
    interface, construction = raw_paths()
    click, refused, alert = interface
    (root/click).write_bytes(fx.render('click').tobytes())
    (root/refused).write_bytes(pcm(contact(rng, 226, .24)).tobytes())
    (root/alert).write_bytes(pcm(bell(916, .63)).tobytes())
    # Loading-screen construction: a CC BY 3.0 jackhammer, CC BY 4.0 hammer, saw and
    # excavator, and a CC0 bulldozer recording (third_party/ATTRIBUTION.md).
    cuts = Path(__file__).with_name('third_party')/'construction'
    for name in construction:
        (sound/(name+'.raw')).write_bytes((cuts/(name+'.pcm')).read_bytes())
    with wave.open(str(sound/'Test.wav'), 'wb') as out:
        out.setparams((1, 2, RATE, 0, 'NONE', ''))
        out.writeframes(fx.render('till').tobytes())
