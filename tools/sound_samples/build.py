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
        credit += ('; pitch-stabilized car engine loop from R03-39-Large Old Auto Starts and Leaves.wav by craigsmith '
                   '(Freesound 481679); CC0-1.0'
                   '; shared pitch-stabilized truck engine loop from R20-30-Truck Drives in Low Gear.wav by craigsmith '
                   '(Freesound 487162); CC0-1.0'
                   '; car horn cut from 1964 Chrysler Horn Honk (Short) by lonemonk, '
                   'https://freesound.org/people/lonemonk/sounds/217138/ '
                   'CC BY 4.0 https://creativecommons.org/licenses/by/4.0/ '
                   '(trimmed, converted to 22050 Hz mono, gain adjusted and faded)'
                   '; police siren loop cut from Old Police Siren.wav by CGEffex, '
                   'https://freesound.org/people/CGEffex/sounds/121902/ '
                   'CC BY 4.0 https://creativecommons.org/licenses/by/4.0/ '
                   '(trimmed, converted to 22050 Hz mono, gain adjusted and looped)'
                   '; rain street sound cut from 003 - Rain on Driveway.wav by Trashcan_Studios, '
                   'https://freesound.org/people/Trashcan_Studios/sounds/575465/ '
                   'CC BY 4.0 https://creativecommons.org/licenses/by/4.0/ '
                   '(trimmed, converted to 22050 Hz mono, low rumble filtered, gain adjusted and faded)')
        credit += ('; places in the city (street bank) cut from: '
                   'Sparrows03.wav by Kimskell (Freesound 628953) CC0-1.0; '
                   '210504 American Robin, dawn song close, roof, urban residential, TORONTO 5am.wav by TRP (Freesound 616969) CC0-1.0; '
                   'Northern Cardinal Closeup by itinerantmonk108 (Freesound 737543) CC0-1.0; '
                   'Distant Dog Bark by qubodup (Freesound 813116) CC0-1.0; '
                   'sh_Antique_Cash_Register_Sale_Ringup.wav by shall555, https://freesound.org/people/shall555/sounds/140222/ CC BY 4.0 https://creativecommons.org/licenses/by/4.0/ (trimmed, converted to 22050 Hz mono, filtered, gain adjusted and faded); '
                   'sh_shop_door_bell_openclose.wav by shall555, https://freesound.org/people/shall555/sounds/72197/ CC BY 4.0 https://creativecommons.org/licenses/by/4.0/ (trimmed, converted to 22050 Hz mono, filtered, gain adjusted and faded); '
                   'roulette_casino_evian.aif by f_ilippo (Freesound 59194) CC0-1.0; '
                   'Church Bell by freekit, https://freesound.org/people/freekit/sounds/863045/ CC BY 4.0 https://creativecommons.org/licenses/by/4.0/ (trimmed, converted to 22050 Hz mono, filtered, gain adjusted and faded); '
                   'BELL.wav by kgeshev (Freesound 378799) CC0-1.0; '
                   'Original Heidelberg Platen Press by simongray (Freesound 490547) CC0-1.0; '
                   'Wooden Gavel Hits by Stefan021 (Freesound 798872) CC0-1.0; '
                   'HOSPITAL TROLLEY 1.wav by hja (Freesound 67287) CC0-1.0; '
                   'Ticker Tape Machine FF652.aif by martinimeniscus (Freesound 199484) CC0-1.0; '
                   'ambient bubbling liquid.aif by plamdi1 (Freesound 95052) CC0-1.0; '
                   'Single Water Bubbles by Kinoton (Freesound 395556) CC0-1.0; '
                   'Printing press room.wav by mr101986 (Freesound 94713) CC0-1.0; '
                   '180820 Boxing bell, various rings dings pulses close distant, Soulpepper TORONTO.flac by TRP (Freesound 571096) CC0-1.0; '
                   'morse static.wav by ERH, https://freesound.org/people/ERH/sounds/34418/ CC BY 4.0 https://creativecommons.org/licenses/by/4.0/ (trimmed, converted to 22050 Hz mono, filtered, gain adjusted and faded); '
                   'Hand Bell.wav by WebbFilmsUK (Freesound 200318) CC0-1.0; '
                   'writing-chalk-med-03.wav by newagesoup, https://freesound.org/people/newagesoup/sounds/377836/ CC BY 4.0 https://creativecommons.org/licenses/by/4.0/ (trimmed, converted to 22050 Hz mono, filtered, gain adjusted and faded); '
                   'Saloon piano, honky tonk by vdublin (Freesound 428149) CC0-1.0; '
                   'Bed Creak Slow by bmusic92 (Freesound 251449) CC0-1.0; '
                   'coins out of wooden box in hand counting.wav by jankisjes (Freesound 187148) CC0-1.0; '
                   'Shaking and Throwing Plastic Dice on a Wooden Table SFX by AnikadeBeer_231312 (Freesound 707911) CC0-1.0')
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
        # A TOML basic string: credits may quote a recording's title.
        value = f'Procedural effects{music} by OpenGOC; {credit}'.replace('\\', '\\\\').replace('"', '\\"')
        out.write(f'sound_provenance = "{value}"\n')
