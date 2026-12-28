# SPDX-License-Identifier: GPL-3.0-or-later
"""Draw the Little Black Book's pencil sketches and leave them where the game build looks for them.

Run from the repository root: python tools/make_black_book_art.py [--blender PATH] [--photos FOLDER] [section ...]
The game embeds target/black-book-art/*.lead when it is built. Without them the book still works, with no drawings.
Each scene is our own models (tools/blender/black_book/scenes.py), lit and photographed in Blender, then drawn in
graphite stroke by stroke (pencil.py). Like the launcher's pictures the drawings are not committed. The PNG beside each
one is only for looking at.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
SCENES = ROOT / 'tools/blender/black_book'
OUT = ROOT / 'target' / 'black-book-art'
SECTIONS = ('fronts', 'raids', 'jobs', 'choosing', 'leaders')
SIDE = 296          # crates/game/src/black_book_sketch.rs expects this size
sys.path.insert(0, str(SCENES))
import pencil  # noqa: E402


def draw(photo, out):
    """One drawing: a byte for each point, row by row, 255 where the graphite is thickest."""
    with np.load(photo) as layers:
        lead = pencil.shrink(pencil.draw(layers), SIDE)
    lead = (lead * 255).round().astype(np.uint8)
    out.mkdir(parents=True, exist_ok=True)
    (out / f'{photo.stem}.lead').write_bytes(lead.tobytes())
    Image.fromarray(255 - lead).save(out / f'{photo.stem}.png')
    return out / f'{photo.stem}.lead'


def draw_all(photos, sections, out):
    with ProcessPoolExecutor(max_workers=min(4, len(sections))) as pool:
        for path in pool.map(draw, [Path(photos) / f'{name}.npz' for name in sections], [out] * len(sections)):
            print(path)


def main():
    args = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    args.add_argument('--blender', default=shutil.which('blender'), help='Blender 5.2 or later (default: the one on PATH)')
    args.add_argument('--photos', help='keep the photographs here, and use the ones already there')
    args.add_argument('sections', nargs='*', help=f'only these: {" ".join(SECTIONS)}')
    args = args.parse_args()
    sections = args.sections or list(SECTIONS)
    if unknown := set(sections) - set(SECTIONS):
        raise SystemExit('no such section: '+', '.join(sorted(unknown)))
    with tempfile.TemporaryDirectory(prefix='black-book-art-') as folder:
        photos = Path(args.photos or folder)
        missing = [name for name in sections if not (photos / f'{name}.npz').is_file()]
        if missing and not args.blender:
            raise SystemExit('Blender was not found: pass --blender PATH')
        if missing:
            subprocess.run([args.blender, '-b', '--factory-startup', '--python-exit-code', '1', '-P',
                            str(SCENES / 'scenes.py'), '--', str(photos.resolve()), *missing], check=True)
        draw_all(photos, sections, OUT)


if __name__ == '__main__':
    main()
