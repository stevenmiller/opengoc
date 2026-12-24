# SPDX-License-Identifier: GPL-3.0-or-later
"""OpenGOC effects bank. Only slot numbers come from the reader contract.

Source GPL-3.0-or-later; compositions and synthesized audio CC0-1.0.
The blast slots share one CC0 or CC BY recording, slot 4A is a CC0 window break, the car and
truck engines (slots 2, 3, 5) are CC0 recordings, the car horn (slot 4), the rain street bed (slot A) and the
police siren (slot 45) are CC BY 4.0 recordings, the other places in the city (PLACE_CLIPS) are cut from CC0 and
CC BY 4.0 recordings and the loading construction cues are cut from CC BY 3.0 and CC BY 4.0 recordings. See
third_party/ATTRIBUTION.md.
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
# The street-bank places (map_sample). The slot set decides the mix settings below; the names are the first
# scenery labels, kept unchanged. What each slot plays: PLACE_CLIPS and rain().
PLACES = {
    7: 'breeze', 8: 'birds', 9: 'street', 10: 'rain', 11: 'wings',
    12: 'till', 13: 'shutter', 0x16: 'bottles', 0x17: 'leaves', 0x18: 'finch',
    0x19: 'piano', 0x1A: 'clock', 0x1C: 'bell', 0x1D: 'typewriter',
    0x1E: 'lathe', 0x1F: 'press', 0x20: 'shop', 0x21: 'boiler', 0x22: 'cups',
    0x23: 'freight', 0x24: 'crane', 0x25: 'slipway', 0x46: 'harbour',
    0x47: 'pulleys', 0x48: 'workbench',
}
# Hold the sustained traffic loops below horns and bells. The pack gain curve is
# 40 log10(level / 4999) dB: -5 dB for the tram and car, -8 dB for the truck in both states.
ROAD_LEVEL = 3100
ENGINE_LEVEL = {0: 2325, 2: 2325, 3: 1956, 5: 1956}
# Match the original ambient voice budget rather than letting eight sounds compete.
VOICES = 5

# Recorded places (owner request 2026-12-21: the synthesized ones were bad and did not fit): cuts of CC0 and CC BY
# recordings in third_party/places (third_party/ATTRIBUTION.md), chosen for the site the game plays each slot at
# (docs/status/sound-inventory.md). File and length in frames; one-shots that start and end at zero.
PLACE_CLIPS = {
    0x07: ('07_sparrows.pcm', 70560), 0x08: ('08_robin.pcm', 66150), 0x09: ('09_cardinal.pcm', 70560),
    0x0B: ('0b_dog_bark.pcm', 22050), 0x0C: ('0c_cash_register.pcm', 61739),
    0x0D: ('0d_shop_door_bell.pcm', 130095), 0x16: ('16_roulette.pcm', 44100),
    0x17: ('17_church_bell_tolls.pcm', 110250), 0x18: ('18_church_bell.pcm', 70560),
    0x19: ('19_platen_press.pcm', 59535), 0x1A: ('1a_gavel.pcm', 39690), 0x1C: ('1c_hospital_trolley.pcm', 77175),
    0x1D: ('1d_ticker_tape.pcm', 52920), 0x1E: ('1e_bubbling.pcm', 52920), 0x1F: ('1f_bubbles.pcm', 52920),
    0x20: ('20_newspaper_press.pcm', 55125), 0x21: ('21_boxing_bell.pcm', 70560), 0x22: ('22_morse.pcm', 55125),
    0x23: ('23_hand_bell.pcm', 121275), 0x24: ('24_chalk.pcm', 52920), 0x25: ('25_saloon_piano.pcm', 132300),
    0x46: ('46_bed_creaks.pcm', 50714), 0x47: ('47_coins.pcm', 52920), 0x48: ('48_dice.pcm', 52920),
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


def recorded(name):
    """A 3.5-second engine loop cut from a CC0 recording (third_party/ATTRIBUTION.md), blended across the join;
    ready-to-mix PCM."""
    x = np.fromfile(Path(__file__).with_name('third_party')/name, dtype='<i2')
    if len(x) != 77175:
        raise ValueError(f'unexpected length of {name}')
    return x


def car():
    """A pitch-stabilized loop from a recording of an old car pulling away."""
    return recorded('car.pcm')


def clip(name, frames):
    """A cut of a CC0 or CC BY recording (third_party/ATTRIBUTION.md); ready-to-mix PCM."""
    x = np.fromfile(Path(__file__).with_name('third_party')/name, dtype='<i2')
    if len(x) != frames:
        raise ValueError(f'unexpected length of {name}')
    return x


def horn():
    """A short car horn honk with the start of its ring."""
    return clip('horn.pcm', 20948)


def siren():
    """One wail of an old motor-driven police siren, rising from 400 Hz to about 790 and falling back; the end
    is blended into the start, so it loops without a seam."""
    return clip('siren.pcm', 67465)


def rain():
    """Six seconds of steady rain on a driveway, faded in over one second and out over one and a half."""
    return clip('rain.pcm', 132300)


def place(slot):
    """The recorded sound of a place in the city (PLACE_CLIPS)."""
    name, frames = PLACE_CLIPS[slot]
    return clip('places/' + name, frames)


def tram(rng):
    """An electric streetcar on the move: gear and motor whine over the hum of wheels on rails, with no wheel-joint
    beat (the train's sound). Every part repeats a whole number of times in the four seconds, so the loop joins."""
    t = clock(4)
    # Stay at cruising speed instead of winding the motor up and down every two seconds.
    phase = TAU*465*t
    gear = np.sin(phase) + .35*np.sin(2*phase) + .12*np.sin(3*phase)
    motor = np.sin(phase/3) + .4*np.sin(2*phase/3)
    whine = .8*(.32*gear + .22*motor)
    wheels = band(rng, t, 60, 380)
    rails = .128*band(rng, t, 900, 1500)
    wire = .05*band(rng, t, 3000, 6500)
    return wheels + rails + wire + whine


def gong(hz, seconds):
    """The driver's foot gong: two quick strikes of a brass bell."""
    y = np.zeros_like(clock(seconds))
    put(y, 0, bell(hz, seconds))
    put(y, .21, .8*bell(hz, seconds - .21))
    return y


def transport(rng, slot):
    if slot == 0:
        return tram(rng)
    if slot == 1:
        return gong(702, 1.4)
    if slot == 0x10:
        return pipe(rng, 326, 1.42, (1, 1.22, 1.5))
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
    if slot == 4:
        # The car horn: a recorded 1964 Chrysler honk, CC BY 4.0 (owner choice 2026-12-21; it replaced the
        # synthesized "ah-oo-gah" motor horn, which replaced a two-pipe tone that sounded like a fart).
        return horn()
    if slot == 0x45:
        # The police car's siren: a recorded old motor siren, CC BY 4.0 (owner choice 2026-12-21; it replaced a
        # synthesized three-second wail).
        return siren()
    if slot in (3, 5):
        # Keep the engine note unchanged when the truck changes moving state.
        return recorded('truck.pcm')
    if slot == 0:
        # Held to the loudness of the other vehicle loops; the whine is brighter than their rumble.
        return pcm(tram(rng), .38, True)
    if slot in ROAD:
        return pcm(transport(rng, slot), .56, slot in LOOPS)
    if slot == 10:
        # One of the street beds: a recorded rain, CC BY 4.0 (owner choice 2026-12-21; it replaced synthesized
        # filtered noise with drops).
        return rain()
    if slot in PLACE_CLIPS:
        return place(slot)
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
    header = struct.pack('<13I', *([0]*8), count, VOICES, 0, 0, 0)
    directory = bytearray()
    payload = bytearray()
    for i in range(count):
        raw = sample(i, explosion).tobytes()
        if i in PLACES:
            priority, level, radius, copies, divisor = 36, 2350, 530, 0, 81
        elif i in ROAD:
            priority, level, radius, copies, divisor = 18, ENGINE_LEVEL.get(i, ROAD_LEVEL), 710, 1, 0 if i in LOOPS else 97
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
