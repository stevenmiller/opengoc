# SPDX-License-Identifier: GPL-3.0-or-later
"""Five more original scores for the house band in rag.py. Audio and compositions CC0-1.0."""
import subprocess

from . import rag


def bars(text):
    result = []
    for line in text.strip().splitlines():
        changes, melody = line.strip().split(':')
        if len(melody.split()) != 8 or not all(c in rag.HARMONY for c in changes.split()):
            raise ValueError(line)
        result.append((changes, melody.strip()))
    return result


# A fast stride strain in two halves, each with its own second ending.
TROLLEY = bars('''
Bb: Bb4 . D F . D C Bb4
F7: A4 C . Eb - F Eb C
Bb: D F . Bb A F . D
D7: F# . D A4 C . D F#
Gm: G D Bb4 . D . g Bb4
C7: C E G . E G Bb G
F7: A . F Eb C . F A
Bb F7: Bb - F D . C A4 F4
''')
TICKETS = bars('''
Eb: g Bb4 Eb G . Eb Bb4 g
Eo: E . Db Bb4 g Bb4 Db E
Bb: D . F A Bb - . F
G7: G D B g F4 . g B
Cm: C . G Eb - C Bb4 g
F7: A4 Eb C A4 F4 C Eb A
Bb: F D . C Bb4 . D F
F7: Eb C A4 F4 . A4 C Eb
''')
TURNSTILE = (TROLLEY + TROLLEY[:7] + bars('Bb Bb7: Bb - . Ab F . D Bb4')
             + TICKETS + TICKETS[:7] + bars('Bb: D . Bb4 - . . Bb -'))

# Three twelve-bar choruses, each with a different soloist.
BACK_STEPS = bars('''
Bb7: . F4 Ab Bb4 - . Db D
Eb7: Eb - . Db Bb4 - g .
Bb7: F4 Ab . Bb4 Db D . F
Bb7: Ab - F . D Db Bb4 .
Eb7: G . Eb Db - . Bb4 g
Eb7: . g Bb4 Db Eb - G .
Bb7: F - . D Db Bb4 - .
G7: g B D F - D . B
C7: C . E G Bb - G E
F7: F Eb . C A4 - . Ab4
Bb7 G7: Bb4 D F Ab G - D .
C7 F7: C Bb4 G4 E4 F4 . Ab4 A4
Bb7: Bb4 . . D Db D F .
Eb7: G - . F Eb . Db Bb4
Bb7: . Ab4 Bb4 . F D F Ab
Bb7: Bb - - . Ab G F .
Eb7: Eb . . G Bb . Db6 Bb
Eb7: G Eb Db . Bb4 . g Bb4
Bb7: Ab4 Bb4 D . F . Ab F
G7: B . D F G Ab G .
C7: E - . G E C . Bb4
F7: A4 . C Eb F G Eb C
Bb7 G7: D Db Bb4 F4 g B D .
C7 F7: E G Bb G F - Eb .
Bb7: F Ab Bb . F . D Db
Eb7: Eb . G Bb - . G Eb
Bb7: D Db Bb4 . F4 Ab4 Bb4 D
Bb7: F - . D Ab - . F
Eb7: G F Eb . Db Eb G .
Eb7: Bb . G F Eb Db Bb4 .
Bb7: Ab4 Bb4 D F - . Ab F
G7: G . . F D B . g
C7: C E G . Bb G . E
F7: Eb - F A . F Eb C
Bb7 F7: D . F Ab A Eb C .
Bb7: Bb4 - . F4 . . Bb4 -
''')

# Minor-key chase. A four-bar ascending answer breaks the repeated ostinato.
SHADOW = bars('''
Gm: g D . Bb4 g . D Bb4
D7: F#4 A4 C . D F# . A
Gm: Bb . A G . D Bb4 g
G7: B D . F G . F D
Cm: Eb g C . Eb G Eb C
Gm: Bb4 . D G A Bb . G
A7 D7: A . E Db D C A4 F#4
Gm: g - D . Bb4 . A4 g
''')
CHASE = bars('''
Dm: D . F A . A F D
A7: Db E G . A - . G
Dm: F . D F A . C6 A
D7: F# - A . D C A4 .
Gm: g Bb4 D . G . F D
C7: E . G Bb G E C Bb4
A7: A4 Db E . G A . E
D7: F# D C A4 F#4 A4 C D
''')
ALLEY = SHADOW + CHASE + SHADOW[:4] + bars('''
Eb: g Bb4 . Eb G . F Eb
Eo: g Bb4 . E G . E Db
D7: F#4 A4 . D F# A F# D
D7: C A4 F#4 . D4 . F#4 A4
''') + SHADOW[:6] + bars('''
D7: F# A D . C A4 F#4 D4
Gm: g - . D . . G -
''')

# The ambient pair leave space for street and interface cues.
TIDE = bars('''
F: A4 - - . C . A4 g
Dm: F4 - - - . . A4 C
Gm: Bb4 - D . . g - .
C7: . E . C Bb4 - - .
F: A4 C F - - . E C
D7: . A4 C D F# - - .
Gm: G - F . D . Bb4 .
C7: g . C - E - . G
''')
MOORINGS = TIDE + bars('''
Dm: A - . F D . A4 .
G7: B D . F - . G .
Cm: Eb - - . C Bb4 . g
F7: A4 . C . Eb - . F
Bb: D - . F Bb - A .
Gm: G . . D Bb4 - D .
C7: E G . E C - . Bb4
C7: g - E4 . G4 . Bb4 C
''') + TIDE[:6] + bars('''
Gm C7: G . D Bb4 C . E .
F: F - - - . . F4 -
''')

RAIN = bars('''
Cm: C . . Eb - G . .
F7: . F Eb . C - . A4
Bb: Bb4 - D . F - . .
G7: . D B . F4 . g B
Cm: Eb - . C Bb4 . g .
Eo: E4 . g . Bb4 Db . .
Bb: D F . D - . C Bb4
G7: B - . g . D . F
''')
AWNING = RAIN + bars('''
Eb: . Bb4 . Eb G - - .
Eb7: Db - . Bb4 g - . .
Bb: . F4 Bb4 . D . F G
Bb7: Ab . F . D - . Bb4
Eb: g - . Bb4 Eb G . .
Eo: E - Db . Bb4 . g .
Dm: D . A4 . F4 . A4 C
G7: B . D - . F . G
''') + RAIN[:6] + bars('''
Cm G7: Eb . C . B . D F
Cm: Eb - C - . . C4 -
''')

# Each tuple selects a score, tempo, transposition, offbeat fraction, seed and arrangement.
TRACKS = [
    ('Last Nickel on the Ferry', ()),
    ('Turnstile Two-Step', (TURNSTILE, 148, 2, .55, 613, 'stride')),
    ('Back Steps Blues', (BACK_STEPS, 111, -2, .65, 119, 'blues')),
    ('Alley with No Exit', (ALLEY, 139, 0, .57, 712, 'house')),
    ('Slack Water', (MOORINGS, 84, 3, .61, 218, 'quay')),
    ('Rain on the Awning', (AWNING, 92, -2, .64, 344, 'rain')),
]


def write_music(folder, ffmpeg):
    folder.mkdir(parents=True, exist_ok=True)
    for i, (title, args) in enumerate(TRACKS, 1):
        print(f'Music {i}: {title}', flush=True)
        pcm = rag.render(*args)
        subprocess.run([ffmpeg, '-v', 'error', '-y', '-f', 's16le', '-ar', str(rag.RATE),
                        '-ac', '2', '-i', 'pipe:0', '-map_metadata', '-1', '-codec:a', 'libmp3lame',
                        '-b:a', '160k', '-bitexact', folder / f'{i}.mp3'],
                       input=pcm.tobytes(), check=True)
