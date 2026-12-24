# SPDX-License-Identifier: GPL-3.0-or-later
"""Render the launcher's desk pictures and leave them where the launcher build looks for them.

Run from the repository root: python tools/make_launcher_art.py [--blender PATH] [--renders FOLDER]
The launcher embeds target/launcher-art/desk.jpg and desk-mods.jpg when it is built. Without them it still
works, on a plain drawn desk. The pictures are our own models; like the other renders they are not committed.
"""
import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'target' / 'launcher-art'
# Two picture pixels for each logical pixel of the window (crates/launcher/src/desk.rs has the same sizes).
SIZES = {'desk': (1720, 1200), 'desk-mods': (2000, 1600)}


def convert(renders, out):
    pictures = {}
    for name, size in SIZES.items():
        with Image.open(Path(renders) / f'{name}.png') as picture:
            if picture.size != size:
                raise SystemExit(f'{name}.png is {picture.size}, expected {size} (a draft render?)')
            pictures[name] = picture.convert('RGB')
    out.mkdir(parents=True, exist_ok=True)
    for name, picture in pictures.items():
        picture.save(out / f'{name}.jpg', quality=93, subsampling=0, optimize=True)
        print(out / f'{name}.jpg')


def main():
    args = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    args.add_argument('--blender', default=shutil.which('blender'), help='Blender 5.2 (default: the one on PATH)')
    args.add_argument('--renders', help='a folder that already holds desk.png and desk-mods.png')
    args = args.parse_args()
    if args.renders:
        return convert(args.renders, OUT)
    if not args.blender:
        raise SystemExit('Blender was not found: pass --blender PATH')
    with tempfile.TemporaryDirectory(prefix='launcher-art-') as folder:
        subprocess.run([args.blender, '-b', '--factory-startup', '-t', '2', '--python-exit-code', '1', '-P',
                        str(ROOT / 'tools/blender/launcher/render.py'), '--', folder], check=True)
        convert(folder, OUT)


if __name__ == '__main__':
    main()
