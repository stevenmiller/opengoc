# SPDX-License-Identifier: GPL-3.0-or-later
"""Render the standalone audition set, not an asset pack. See docs/status/sound-inventory.md."""
import argparse
from pathlib import Path
import subprocess
import wave

import effects
import rag


def wav(path, rate, channels, pcm):
    with wave.open(str(path), 'wb') as out:
        out.setparams((channels, 2, rate, 0, 'NONE', 'not compressed'))
        out.writeframes(pcm.tobytes())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out', type=Path, help='new directory outside the checkout')
    parser.add_argument('--ffmpeg', default='ffmpeg', help='FFmpeg executable with the libmp3lame encoder')
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    for name in effects.EFFECTS:
        pcm = effects.render(name)
        (args.out / (name+'.raw')).write_bytes(pcm.tobytes())
        wav(args.out / (name+'.wav'), effects.RATE, 1, pcm)
        if name == 'burst':
            period = round(.166*effects.RATE)
            (args.out / 'automatic-loop.raw').write_bytes(pcm[:period].tobytes())
            (args.out / 'automatic-tail.raw').write_bytes(pcm[3*period:].tobytes())
    master = args.out / 'ferry.wav'
    wav(master, rag.RATE, 2, rag.render())
    subprocess.run([args.ffmpeg, '-v', 'error', '-n', '-i', master, '-map_metadata', '-1',
                    '-codec:a', 'libmp3lame', '-b:a', '160k', '-bitexact', args.out / 'ferry.mp3'], check=True)


if __name__ == '__main__':
    main()
