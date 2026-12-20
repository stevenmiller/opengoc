# SPDX-License-Identifier: GPL-3.0-or-later
"""Optional audio layer for the art generator. The default path needs no NumPy."""
import hashlib
from pathlib import Path
import shutil
import tempfile


# These two resources are absent in the default pack. Only reset files we
# generated, never take filenames from the marker or remove edited data.
EXTRAS = ('Sound/Sound.dat', 'Data/Log.dat')
MARKER = 'synth-audio.sha256'


def fingerprint(root):
    return ''.join(hashlib.sha256((root/p).read_bytes()).hexdigest()+'\n' for p in EXTRAS)


def check_destination(root, enabled):
    marker = root / MARKER
    if marker.is_file():
        if not all((root/p).is_file() for p in EXTRAS) or marker.read_text('ascii') != fingerprint(root):
            raise ValueError('edited or incomplete generated sound files; use a new output folder')
    elif enabled and any((root/p).exists() for p in EXTRAS):
        raise ValueError('a sound bank or gain curve already exists; use a new output folder')


def reset(root):
    marker = root / MARKER
    if marker.is_file():
        check_destination(root, False)
        for p in EXTRAS:
            (root/p).unlink()
        marker.unlink()


def generate(root, ffmpeg, explosion='a'):
    from .bank import write_effects

    with tempfile.TemporaryDirectory() as tmp:
        staged = Path(tmp)
        write_effects(staged, explosion)
        if ffmpeg:
            from .songbook import write_music
            write_music(staged/'Music', ffmpeg)
        for src in staged.glob('*/*'):
            path = root / src.relative_to(staged)
            path.parent.mkdir(exist_ok=True)
            shutil.copyfile(src, path)
    (root/MARKER).write_text(fingerprint(root), encoding='ascii')
    with (root/'manifest.toml').open('a', encoding='utf-8') as out:
        music = ' and six compositions' if ffmpeg else ''
        credit = 'Explosion.mp3 by florianreichelt (Freesound 563010); CC0-1.0'
        if explosion == 'b':
            credit = ('CC0-1.0 except Nearby explosion with debris.wav by juskiddink, '
                      'https://freesound.org/people/juskiddink/sounds/108641/ '
                      'CC BY 4.0 https://creativecommons.org/licenses/by/4.0/ '
                      '(trimmed, converted to 22050 Hz mono, gain adjusted and faded)')
        credit += '; break-window.mp3 by Kneeling (Freesound 448004); CC0-1.0'
        credit += ('; car engine loop cut from R03-39-Large Old Auto Starts and Leaves.wav by craigsmith '
                   '(Freesound 481679); CC0-1.0'
                   '; truck engine loops cut from R20-30-Truck Drives in Low Gear.wav by craigsmith '
                   '(Freesound 487162); CC0-1.0')
        credit += ('; loading construction sounds cut from jackhammer.wav by Tomlija, '
                   'https://freesound.org/people/Tomlija/sounds/98859/ '
                   'CC BY 3.0 https://creativecommons.org/licenses/by/3.0/ '
                   '(Jackhammer cue, converted to 22050 Hz mono, gain adjusted and faded); '
                   '"Hammering Nails, Close, A.wav" by InspectorJ (www.jshaw.co.uk) of Freesound.org, '
                   'https://freesound.org/people/InspectorJ/sounds/406048/ '
                   'CC BY 4.0 https://creativecommons.org/licenses/by/4.0/ (trimmed, converted to 22050 Hz mono, gain adjusted and faded); '
                   'WOOD_SAW_LONG_001.wav by JoelAudio, https://freesound.org/people/JoelAudio/sounds/135860/ '
                   'CC BY 4.0 (trimmed, converted to 22050 Hz, gain adjusted and faded); '
                   'AMBCnst_Excavator At work.Huge Pile Of soil.Embankment.Renovation 1_EM.wav by newlocknew, '
                   'https://freesound.org/people/newlocknew/sounds/706600/ CC BY 4.0 (trimmed, converted to 22050 Hz mono, gain adjusted and faded); '
                   'bulldozer.wav by jasonlee3071 (Freesound 688611); CC0-1.0')
        out.write(f'sound_provenance = "Procedural effects{music} by OpenGOC; {credit}"\n')
