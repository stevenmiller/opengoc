# SPDX-License-Identifier: GPL-3.0-or-later
"""'Last Nickel on the Ferry' — original 32-bar small-band rag, CC0-1.0 audio.
The score and synthesizers are written here; no MIDI, sample bank or soundfont.
"""
import numpy as np

RATE = 44100
BEAT = 60 / 128
TAU = 2*np.pi

# Roots, walking approach notes and closed piano voicings. B-flat major.
HARMONY = {
    'Bb': (34, 41, (58, 62, 65, 67)), 'G7': (31, 38, (59, 62, 65, 67)),
    'Cm': (36, 43, (58, 60, 63, 67)), 'F7': (29, 36, (57, 60, 63, 65)),
    'Eb': (39, 34, (55, 58, 63, 67)), 'Eo': (40, 34, (55, 58, 61, 64)),
    'D7': (38, 33, (54, 57, 60, 62)), 'C7': (36, 31, (55, 58, 60, 64)),
    'A7': (33, 40, (55, 57, 61, 64)), 'Dm': (38, 33, (57, 60, 62, 65)),
    'Gm': (31, 38, (55, 58, 62, 65)), 'Bb7': (34, 41, (56, 58, 62, 65)),
    'Eb7': (39, 34, (55, 58, 61, 63)), 'F': (29, 36, (57, 60, 64, 65)),
}

# Eighth-note positions; a dot breathes, a dash holds. Each line is a bar.
# In the middle eight the horn takes the tune while the reed answers below.
A = [
    ('Bb', '. D F G - F D C'), ('G7', 'B - D . F E D B'),
    ('Cm', 'C Eb G - . G A Bb'), ('F7', 'A - F . C - Eb E'),
    ('Bb', 'F . D F - G Bb A'), ('G7', 'G - . F D B g a'),
    ('Cm F7', 'c - Eb G A . F D'), ('Bb F7', 'C Bb4 - . . a c Db'),
]
A2 = [
    ('Bb', 'D - F G - . F D'), ('G7', 'B D F . E - D B'),
    ('Cm', 'C . Eb G - Bb A G'), ('F7', 'A F - C Eb - . E'),
    ('Bb D7', 'F . Bb A F# - A F#'), ('G7', 'G - D B g . a B'),
    ('Cm F7', 'C G Eb C A4 . C A4'), ('Bb', 'Bb4 - - . F4 G4 A4 Bb4'),
]
B = [
    ('D7', 'A . F# A - C6 A F#'), ('G7', 'G . B5 G F - D .'),
    ('C7', 'E . G Bb - G E C'), ('F7', 'Eb - C . A4 C Eb F'),
    ('D7', 'F# A - C6 A . F# D'), ('G7', 'G B . G F D B g'),
    ('C7', 'E - . G Bb A G E'), ('F7', 'F - Eb C . a c Db'),
]
LAST = A[:4] + [
    ('Bb', 'F D Bb4 D F G A Bb'), ('Eb Eo', 'G . Eb G E - Db Bb4'),
    ('Bb F7', 'D F Bb . A . F Eb'), ('Bb', 'D - C Bb4 - . Bb -'),
]
SCORE = A + A2 + B + LAST


def key(token):
    # Lowercase shorthand is the pickup in the lower octave.
    if token in ('g', 'a', 'c', 'B'):
        return {'g': 67, 'a': 69, 'c': 72, 'B': 71}[token]
    octave = int(token[-1]) if token[-1].isdigit() else 5
    letter = token.rstrip('456')
    return 12*(octave+1) + {'C': 0, 'Db': 1, 'D': 2, 'Eb': 3, 'E': 4, 'F': 5,
                            'F#': 6, 'G': 7, 'Ab': 8, 'A': 9, 'Bb': 10, 'B': 11}[letter]


def voice(rng, part, note, length):
    hz = 440*2**((note-69)/12)
    release = {'keys': .17, 'horn': .052, 'reed': .031, 'bass': .11, 'chop': .04}[part]
    t = np.arange(round((length+release)*RATE))/RATE
    ph = TAU*hz*t
    if part in ('horn', 'reed'):
        brass = part == 'horn'
        scoop = (.038 if brass else .013) * np.exp(-t/.023)
        drift = .0045*np.sin(TAU*5.8*t)*np.minimum(t/.2, 1)
        p = TAU*hz/RATE*np.cumsum(1-scoop+drift)
        weights = ([1, .75, .51, .38, .25, .14, .08, .05] if brass
                   else [1, .11, .57, .08, .26, .04, .13, .02, .06])
        x = sum(a*np.sin(p*k)*np.exp(-.49*k*t) for k, a in enumerate(weights, 1))
        x += .026*rng.standard_normal(len(t))*np.exp(-t*22)
        attack = .014 if brass else .009
    elif part == 'bass':
        p = ph - hz*.005*np.exp(-t*42)
        x = (np.sin(p)+.63*np.sin(2*p)*np.exp(-5*t)+.27*np.sin(3*p))*np.exp(-3*t)
        x += .21*rng.standard_normal(len(t))*np.exp(-t*115)
        attack = .003
    else:
        # Paired strings with widening partials, felt attack and key release.
        chop = part == 'chop'
        x = np.zeros_like(t)
        for k, a in enumerate([1, .48, .36, .19, .12, .08, .05], 1):
            p = ph*k*(1+.00012*k*k)
            pair = np.sin(p) + .78*np.sin(p*1.0024)
            x += a*pair*np.exp(-(2.3+.94*k+(11 if chop else 0))*t)
        x += rng.standard_normal(len(t))*.13*np.exp(-160*t)
        attack = .00085
    return x*(-np.expm1(-t/attack))*np.exp(-6*np.maximum(0, t-length)/release)


def render(score=SCORE, bpm=128, shift=0, swing=.60, seed=5239, band='house'):
    rng = np.random.default_rng(seed)
    beat_seconds = 60/bpm
    quiet = band in ('quay', 'rain')
    mix = np.zeros((round(RATE*(4*len(score)*beat_seconds+1)), 2))

    def add(beat, x, gain, pan):
        i = max(0, round((beat*beat_seconds+.02+rng.uniform(-.004, .004))*RATE))
        mix[i:i+len(x)] += x[:, None]*gain*rng.uniform(.94, 1.06)*np.sqrt([1-pan, 1+pan])

    def play(part, beat, note, sustain, gain, pan):
        add(beat, voice(rng, part, note+shift, sustain*beat_seconds), gain, pan)

    def shuffle(i):
        return i//2 + swing*(i%2)

    # Small trap set: wire brushes, low drum, wood rim and a ticking cymbal.
    t = np.arange(int(RATE*.45))/RATE
    noise = rng.standard_normal(len(t))
    hat = np.diff(noise, prepend=0)*np.exp(-t*43)
    brush = np.diff(noise, prepend=0)*np.exp(-((t-.058)/.042)**2)
    kick = np.sin(TAU*(58*t+1.38*(1-np.exp(-t/.015))))*np.exp(-17*t)
    rim = (np.sin(TAU*428*t)+.47*np.sin(TAU*1340*t)+.48*noise)*np.exp(-65*t)
    for bar, (changes, line) in enumerate(score):
        base = 4*bar
        tokens = line.split()
        assert len(tokens) == 8
        bridge = 16 <= bar < 24
        ending = bar == len(score)-1
        for i, token in enumerate(tokens):
            if token in ('.', '-'):
                continue
            j = i+1
            while j < 8 and tokens[j] == '-':
                j += 1
            pitch = key(token)
            at = base + shuffle(i)
            length = (shuffle(j)-shuffle(i)) * (.72 if i%2 else .86)
            if quiet:
                # Trade phrases in the background duets. No drum fills or brass.
                lead = 'reed' if (bar//4 + (band == 'rain')) % 2 else 'keys'
                play(lead, at, pitch-12 if lead == 'reed' else pitch, length, .21, .18)
                continue
            if band == 'blues':
                lead = ('horn', 'keys', 'reed')[bar//12]
                play(lead, at, pitch-12 if lead == 'horn' else pitch, length, .29, .15)
                if bar >= 24 and i in (0, 3, 6):
                    play('keys', at, pitch-12, length, .15, -.25)
                continue
            if band == 'stride':
                play('keys', at, pitch, length, .31, -.17)
                if 8 <= bar < 24 and i in (0, 3, 4, 7):
                    play('reed', at, pitch-12, length*.94, .23, .25)
                continue
            if bar < 8 or bar >= 24:
                play('keys', at, pitch, length, .29, -.23)
            if bar >= 8:
                play('horn' if bridge else 'reed', at, pitch-12 if bridge else pitch,
                     length, .26 if bridge else .23, .21)
            if (8 <= bar < 16 and i in (0, 5)) or (bar >= 24 and i%2 == 0):
                play('horn', at, pitch-12, length*.81, .14, .41)
            if bridge and i >= 5:
                play('keys', at, pitch, length, .25, -.27)
        chords = changes.split()
        for beat in range(4):
            pos = base+beat
            root, fifth, keys = HARMONY[chords[-1 if beat >= 2 else 0]]
            if ending and beat == 2:
                continue
            stop = ending and beat == 3
            if beat%2 == 0 or stop:
                bass = root if beat == 0 or len(chords) == 2 or stop else fifth
                if quiet:
                    play('bass', pos, bass, 1.28, .36, -.03)
                    add(pos, brush, .025, -.16)
                    continue
                play('bass', pos, bass, .88, .55, -.03)
                play('keys', pos, bass+12, .58, .21, -.24)
                add(pos, kick, .19, 0)
            if quiet:
                for k, note in enumerate(keys):
                    play('keys', pos+.022*k, note, .68, .087, -.28)
                continue
            if beat%2 or ending:
                for k, note in enumerate(keys):
                    play('keys', pos+.007*k, note, .24 if not stop else .88, .135, -.32)
                add(pos, rim, .13, .18)
                add(pos-.10, brush, .054, -.12)
            if not ending:
                add(pos, hat, .043, .42)
                if beat%2:
                    add(pos+swing, hat, .032, .42)
                if bar >= 8 and (beat%2 or bridge):
                    for note in keys[1:]:
                        play('chop', pos+swing, note, .16, .076, .42)
            if bar%8 == 7 and beat == 3 and not ending:
                for k in range(3):
                    add(pos+k/3, rim, .13+.043*k, .11)
    # Short, asymmetric early reflections; no recorded room impulse.
    for delay, level in [(.027, .11), (.043, .08), (.073, .065), (.108, .041)]:
        n = round(RATE*delay)
        mix[n:] += mix[:-n, ::-1]*level
    mix = np.tanh(mix*.56)
    mix[-RATE:] *= np.linspace(1, 0, RATE)[:, None]
    return np.rint(mix*24300).astype('<i2')
